//! An open lobby: who sits where before the match starts. Knows nothing of connections or the
//! simulation; clients are identified by their connection ID.

use std::collections::{BTreeMap, BTreeSet};

use rts_ai::BotProfile;
use rts_proto::{
    compute_slot_team_id, default_map_size_for_players, map_size_dimensions, map_size_from_dims,
    map_type_to_map_id, normalize_map_size, normalize_map_type, LobbyHumanInfo, LobbySlotView,
    LobbySummary, ServerLobbyMsg, SlotAssignTarget, SlotOccupant, DEFAULT_AI_DIFFICULTY,
    DEFAULT_MAP_TYPE, MAX_PLAYERS,
};
use rts_sim::types::MapId;

use crate::config::MatchSettings;
use crate::layouts::LobbyLayout;

/// Bot that fills the slots of a new lobby, and that replaces unknown profiles.
const DEFAULT_BOT: BotProfile = BotProfile::NeonHigh;

/// Why a lobby request was refused. The client shows `message`; `code` is for programs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LobbyError {
    pub code: &'static str,
    pub message: String,
}

impl LobbyError {
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn already_in_match() -> Self {
        Self::new("invalid_request", "already in an active match")
    }

    fn spectators_full() -> Self {
        Self::new("lobby_full", "spectator slots full")
    }
}

/// The map, seed, team count and size that a layout is made for.
pub(crate) type LayoutKey = (MapId, u64, u8, u32);

type LobbyResult<T = ()> = Result<T, LobbyError>;

/// What a match is called and how it is set up, before and after it starts.
#[derive(Debug, Clone)]
pub(crate) struct MatchInfo {
    pub match_id: u32,
    pub match_name: String,
    pub map_type: String,
    pub settings: MatchSettings,
}

impl MatchInfo {
    pub fn map_size(&self) -> String {
        map_size_from_dims(self.settings.map_width, self.settings.map_height).to_string()
    }

    /// Map layout this match actually plays on, after falling back for unsupported settings.
    pub fn resolved_map(&self) -> MapId {
        map_type_to_map_id(&self.map_type).resolve(
            self.settings.team_count,
            u32::from(self.settings.map_width),
            u32::from(self.settings.map_height),
        )
    }

    /// What the layout of this match depends on. `None` if its map has no layouts.
    pub fn layout_key(&self) -> Option<LayoutKey> {
        let map = self.resolved_map();
        let MatchSettings {
            map_seed,
            team_count,
            map_width,
            ..
        } = self.settings;
        (map != MapId::Classic).then(|| (map, map_seed, team_count, u32::from(map_width)))
    }

    /// Corrects the team count to what the selected map supports.
    fn enforce_map_limits(&mut self) {
        let map = map_type_to_map_id(&self.map_type);
        self.settings.team_count = map.clamp_teams(self.settings.team_count);
    }

    pub fn summary(&self) -> LobbySummary {
        LobbySummary {
            match_id: self.match_id,
            match_name: self.match_name.clone(),
            host_name: "Host".to_string(),
            human_count: 0,
            disconnected_humans: 0,
            max_players: self.settings.max_players,
            team_count: self.settings.team_count,
            map_type: self.map_type.clone(),
            map_size: self.map_size(),
            map_width: self.settings.map_width,
            map_height: self.settings.map_height,
            in_progress: false,
        }
    }
}

/// What a client asks for when it hosts a match.
pub(crate) struct NewLobby {
    pub match_name: String,
    pub max_players: u8,
    pub commander_name: String,
    pub map_seed: u64,
    pub team_count: Option<u8>,
    pub map_type: Option<String>,
    pub map_size: Option<String>,
    pub ai_difficulty: Option<u8>,
    pub unit_cap_per_player: u16,
}

/// Changes to the settings of an open lobby. `None` keeps the current value.
pub(crate) struct LobbyUpdate {
    pub map_seed: Option<u64>,
    pub team_count: Option<u8>,
    pub map_type: Option<String>,
    pub map_size: Option<String>,
    pub match_name: Option<String>,
    pub ai_difficulty: Option<u8>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Occupant {
    Human { client_id: u64 },
    Bot { profile: BotProfile },
    Unoccupied,
}

#[derive(Debug, Clone)]
pub(crate) struct Slot {
    pub team_id: u8,
    pub occupant: Occupant,
}

pub(crate) struct Lobby {
    pub info: MatchInfo,
    pub layout: LobbyLayout,
    slots: Vec<Slot>,
    /// Everyone in the lobby, whether in a slot or spectating, and their names.
    humans: BTreeMap<u64, String>,
    spectators: Vec<u64>,
    host: Option<u64>,
    max_spectators: usize,
}

impl Lobby {
    /// A lobby hosted by `client_id`, in slot 0, with bots in all other slots.
    pub fn hosted(match_id: u32, client_id: u64, new: NewLobby, max_spectators: u8) -> Self {
        let max_players = new.max_players.clamp(2, MAX_PLAYERS);
        let map_size = normalize_map_size(
            new.map_size.as_deref(),
            default_map_size_for_players(max_players),
        );
        let (map_width, map_height) = map_size_dimensions(&map_size);
        let mut info = MatchInfo {
            match_id,
            match_name: sanitize_name(&new.match_name, "Ochre Skirmish", 48),
            map_type: normalize_map_type(new.map_type.as_deref()),
            settings: MatchSettings {
                map_seed: new.map_seed,
                map_width,
                map_height,
                team_count: clamp_team_count(new.team_count.unwrap_or(2), max_players),
                max_players,
                unit_cap_per_player: new.unit_cap_per_player,
                ai_difficulty: new.ai_difficulty.unwrap_or(DEFAULT_AI_DIFFICULTY).min(3),
            },
        };
        info.enforce_map_limits();
        let mut lobby = Self::with_slots(
            info,
            Occupant::Bot {
                profile: DEFAULT_BOT,
            },
            max_spectators,
        );
        let name = sanitize_name(&new.commander_name, "Commander", 32);
        lobby.slots[0].occupant = Occupant::Human { client_id };
        lobby.humans.insert(client_id, name);
        lobby.host = Some(client_id);
        lobby
    }

    /// A lobby of empty slots, hosted by the first client to join. Slot `i` is on team
    /// `slot_teams[i]`, or on a balanced team if that is missing.
    pub fn unhosted(
        match_id: u32,
        mut settings: MatchSettings,
        slot_teams: &[u8],
        max_spectators: u8,
    ) -> Self {
        settings.max_players = settings.max_players.clamp(2, MAX_PLAYERS);
        settings.team_count = clamp_team_count(settings.team_count, settings.max_players);
        let last_team = settings.team_count - 1;
        let info = MatchInfo {
            match_id,
            match_name: "Default Match".to_string(),
            map_type: DEFAULT_MAP_TYPE.to_string(),
            settings,
        };
        let mut lobby = Self::with_slots(info, Occupant::Unoccupied, max_spectators);
        for (slot, &team) in lobby.slots.iter_mut().zip(slot_teams) {
            slot.team_id = team.min(last_team);
        }
        lobby
    }

    fn with_slots(info: MatchInfo, occupant: Occupant, max_spectators: u8) -> Self {
        let slot = Slot {
            team_id: 0,
            occupant,
        };
        let mut lobby = Self {
            slots: vec![slot; info.settings.max_players as usize],
            info,
            layout: LobbyLayout::default(),
            humans: BTreeMap::new(),
            spectators: Vec::new(),
            host: None,
            max_spectators: max_spectators as usize,
        };
        lobby.balance_teams();
        lobby
    }

    /// Splits the slots into contiguous teams of even size.
    fn balance_teams(&mut self) {
        let MatchSettings {
            max_players,
            team_count,
            ..
        } = self.info.settings;
        for (i, slot) in self.slots.iter_mut().enumerate() {
            slot.team_id = compute_slot_team_id(i as u8, max_players, team_count);
        }
    }

    pub fn members(&self) -> impl Iterator<Item = u64> + '_ {
        self.humans.keys().copied()
    }

    pub fn require_host(&self, client_id: u64) -> LobbyResult {
        if self.host == Some(client_id) {
            return Ok(());
        }
        Err(LobbyError::new(
            "not_host",
            "only the lobby host may perform this action",
        ))
    }

    /// Seats a client in the first empty slot, else in place of the first bot, else as a spectator.
    pub fn join(&mut self, client_id: u64, name: &str) -> LobbyResult {
        let name = sanitize_name(name, &format!("Commander {client_id}"), 32);
        let first = |wanted: fn(&Occupant) -> bool| {
            self.slots.iter().position(|slot| wanted(&slot.occupant))
        };
        let free_slot = first(|o| matches!(o, Occupant::Unoccupied))
            .or_else(|| first(|o| matches!(o, Occupant::Bot { .. })));
        match free_slot {
            Some(i) => self.slots[i].occupant = Occupant::Human { client_id },
            None => self.add_spectator(client_id)?,
        }
        self.humans.insert(client_id, name);
        self.host.get_or_insert(client_id);
        Ok(())
    }

    pub fn leave(&mut self, client_id: u64) {
        self.vacate(client_id);
        self.humans.remove(&client_id);
        if self.host == Some(client_id) {
            self.host = self.pick_next_host();
        }
    }

    /// Players come before spectators.
    fn pick_next_host(&self) -> Option<u64> {
        let players = self.slots.iter().filter_map(|slot| match slot.occupant {
            Occupant::Human { client_id } => Some(client_id),
            _ => None,
        });
        players.chain(self.spectators.iter().copied()).next()
    }

    pub fn update(&mut self, update: LobbyUpdate) {
        let info = &mut self.info;
        let old_teams = info.settings.team_count;
        let rebalance = update.team_count.is_some();
        if let Some(seed) = update.map_seed {
            info.settings.map_seed = seed;
        }
        if let Some(map_type) = update.map_type {
            info.map_type = normalize_map_type(Some(&map_type));
        }
        if let Some(size) = update.map_size {
            let size = normalize_map_size(Some(&size), &info.map_size());
            (info.settings.map_width, info.settings.map_height) = map_size_dimensions(&size);
        }
        if let Some(name) = update.match_name {
            info.match_name = sanitize_name(&name, &info.match_name, 48);
        }
        if let Some(difficulty) = update.ai_difficulty {
            info.settings.ai_difficulty = difficulty.min(3);
        }
        if let Some(teams) = update.team_count {
            info.settings.team_count = clamp_team_count(teams, info.settings.max_players);
        }
        info.enforce_map_limits();
        if rebalance || info.settings.team_count != old_teams {
            self.balance_teams();
        }
    }

    /// The host puts someone into a slot. A human already in another slot trades places with the
    /// occupant; otherwise a human who loses the slot becomes a spectator.
    pub fn assign_slot(&mut self, slot_index: u8, target: SlotAssignTarget) -> LobbyResult {
        let i = self.slot(slot_index)?;
        let displaced = match self.slots[i].occupant {
            Occupant::Human { client_id } => Some(client_id),
            _ => None,
        };
        let occupant = match target {
            SlotAssignTarget::Human { client_id } => {
                if !self.humans.contains_key(&client_id) {
                    return Err(LobbyError::new(
                        "invalid_request",
                        "selected human player is not connected to this lobby",
                    ));
                }
                if let Some(old) = self.slot_of(client_id) {
                    self.swap_occupants(i, old);
                    return Ok(());
                }
                self.spectators.retain(|&c| c != client_id);
                Occupant::Human { client_id }
            }
            SlotAssignTarget::Bot { profile } => Occupant::Bot {
                profile: BotProfile::from_id(profile.trim()).unwrap_or(DEFAULT_BOT),
            },
            SlotAssignTarget::Unoccupied => Occupant::Unoccupied,
        };
        if let Some(client_id) = displaced {
            self.add_spectator(client_id)?;
        }
        self.slots[i].occupant = occupant;
        Ok(())
    }

    /// A client moves itself to a slot without a human. Returns whether anything changed.
    pub fn take_slot(&mut self, client_id: u64, slot_index: u8) -> LobbyResult<bool> {
        let i = self.slot(slot_index)?;
        if let Occupant::Human { client_id: owner } = self.slots[i].occupant {
            if owner == client_id {
                return Ok(false);
            }
            return Err(LobbyError::new(
                "slot_taken",
                "cannot take a slot occupied by another human player",
            ));
        }
        if let Some(old) = self.slot_of(client_id) {
            self.swap_occupants(i, old);
        } else {
            self.spectators.retain(|&c| c != client_id);
            self.slots[i].occupant = Occupant::Human { client_id };
        }
        Ok(true)
    }

    /// A client gives up its slot to watch. Returns whether anything changed.
    pub fn spectate(&mut self, client_id: u64) -> LobbyResult<bool> {
        if self.spectators.contains(&client_id) {
            return Ok(false);
        }
        self.add_spectator(client_id)?;
        if let Some(i) = self.slot_of(client_id) {
            self.slots[i].occupant = Occupant::Unoccupied;
        }
        Ok(true)
    }

    fn slot(&self, slot_index: u8) -> LobbyResult<usize> {
        let i = slot_index as usize;
        if i >= self.slots.len() {
            return Err(LobbyError::new("invalid_slot", "slot_index out of range"));
        }
        Ok(i)
    }

    fn slot_of(&self, client: u64) -> Option<usize> {
        self.slots
            .iter()
            .position(|slot| slot.occupant == Occupant::Human { client_id: client })
    }

    fn swap_occupants(&mut self, a: usize, b: usize) {
        let (team_a, team_b) = (self.slots[a].team_id, self.slots[b].team_id);
        self.slots.swap(a, b);
        self.slots[a].team_id = team_a;
        self.slots[b].team_id = team_b;
    }

    fn vacate(&mut self, client_id: u64) {
        if let Some(i) = self.slot_of(client_id) {
            self.slots[i].occupant = Occupant::Unoccupied;
        }
        self.spectators.retain(|&c| c != client_id);
    }

    fn add_spectator(&mut self, client_id: u64) -> LobbyResult {
        if self.spectators.len() >= self.max_spectators {
            return Err(LobbyError::spectators_full());
        }
        self.spectators.push(client_id);
        Ok(())
    }

    /// The occupied slots, in player ID order, if there are enough for a match.
    pub fn starting_slots(&self) -> LobbyResult<Vec<Slot>> {
        let occupied: Vec<Slot> = self
            .slots
            .iter()
            .filter(|slot| slot.occupant != Occupant::Unoccupied)
            .cloned()
            .collect();
        let teams: BTreeSet<u8> = occupied.iter().map(|slot| slot.team_id).collect();
        if teams.len() < 2 {
            return Err(LobbyError::new(
                "cannot_start",
                "Need at least 2 occupied slots on at least 2 different teams to start",
            ));
        }
        Ok(occupied)
    }

    pub fn spectators(&self) -> &[u64] {
        &self.spectators
    }

    pub fn name_of(&self, client_id: u64) -> String {
        self.humans.get(&client_id).cloned().unwrap_or_default()
    }

    pub fn summary(&self) -> LobbySummary {
        let mut summary = self.info.summary();
        if let Some(host) = self.host {
            summary.host_name = self.name_of(host);
        }
        summary.human_count = self.humans.len().min(u8::MAX as usize) as u8;
        summary
    }

    /// The whole lobby as `your_client_id` is told about it.
    pub fn detail_for(&self, your_client_id: u64) -> ServerLobbyMsg {
        let human = |client_id: u64| LobbyHumanInfo {
            client_id,
            name: self.name_of(client_id),
        };
        let MatchInfo {
            match_id,
            match_name,
            map_type,
            settings,
        } = &self.info;
        ServerLobbyMsg::LobbyDetail {
            match_id: *match_id,
            match_name: match_name.clone(),
            host_client_id: self.host.unwrap_or(0),
            your_client_id,
            map_seed: settings.map_seed,
            team_count: settings.team_count,
            map_type: map_type.clone(),
            map_size: self.info.map_size(),
            map_width: settings.map_width,
            map_height: settings.map_height,
            max_players: settings.max_players,
            ai_difficulty: settings.ai_difficulty,
            slots: (0..)
                .zip(&self.slots)
                .map(|(slot_index, slot)| LobbySlotView {
                    slot_index,
                    team_id: slot.team_id,
                    occupant: match &slot.occupant {
                        Occupant::Human { client_id } => SlotOccupant::Human {
                            client_id: *client_id,
                            name: self.name_of(*client_id),
                        },
                        Occupant::Bot { profile } => SlotOccupant::Bot {
                            profile: profile.id().to_string(),
                        },
                        Occupant::Unoccupied => SlotOccupant::Unoccupied,
                    },
                })
                .collect(),
            spectators: self.spectators.iter().copied().map(human).collect(),
            connected_humans: self.members().map(human).collect(),
        }
    }
}

fn clamp_team_count(teams: u8, max_players: u8) -> u8 {
    teams.clamp(2, max_players.min(rts_sim::MAX_TEAMS as u8))
}

fn sanitize_name(raw: &str, fallback: &str, max_chars: usize) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(max_chars).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings(max_players: u8) -> MatchSettings {
        MatchSettings {
            map_seed: 1,
            map_width: 224,
            map_height: 224,
            team_count: 2,
            max_players,
            unit_cap_per_player: 60,
            ai_difficulty: 1,
        }
    }

    /// Clients `1..=clients` join a lobby of `max_players` empty slots.
    fn lobby(max_players: u8, max_spectators: u8, clients: u64) -> Lobby {
        let mut lobby = Lobby::unhosted(7, settings(max_players), &[], max_spectators);
        for id in 1..=clients {
            lobby.join(id, &format!("c{id}")).unwrap();
        }
        lobby
    }

    fn seats(lobby: &Lobby) -> Vec<Option<u64>> {
        let seat = |slot: &Slot| match slot.occupant {
            Occupant::Human { client_id } => Some(client_id),
            _ => None,
        };
        lobby.slots.iter().map(seat).collect()
    }

    fn give_to_bot(lobby: &mut Lobby, slot_index: u8) -> LobbyResult {
        let profile = "sonnet_high".to_string();
        lobby.assign_slot(slot_index, SlotAssignTarget::Bot { profile })
    }

    #[test]
    fn unhosted_lobby_keeps_exact_settings_and_is_hosted_by_the_first_to_join() {
        let mut lobby = Lobby::unhosted(7, settings(3), &[0, 0, 1], 1);
        lobby.join(2, "first").unwrap();
        lobby.join(1, "second").unwrap();
        assert_eq!(lobby.host, Some(2));
        assert_eq!(seats(&lobby), [Some(2), Some(1), None]);
        let teams: Vec<u8> = lobby.slots.iter().map(|s| s.team_id).collect();
        assert_eq!(teams, [0, 0, 1]);
        assert_eq!(lobby.info.settings, settings(3));
    }

    #[test]
    fn spectator_limit_holds_however_someone_becomes_a_spectator() {
        let mut lobby = lobby(2, 1, 3); // slots full: 3 becomes the one spectator
        assert_eq!(lobby.spectators, [3]);
        let full = Err(LobbyError::spectators_full());
        assert_eq!(lobby.join(4, "d"), full);
        assert!(!lobby.humans.contains_key(&4));
        assert_eq!(lobby.spectate(2).map(drop), full);
        assert_eq!(lobby.assign_slot(1, SlotAssignTarget::Unoccupied), full);
        assert_eq!(give_to_bot(&mut lobby, 1), full);
        assert_eq!(seats(&lobby), [Some(1), Some(2)]);
        // Trading places with a spectator needs no extra room.
        lobby
            .assign_slot(1, SlotAssignTarget::Human { client_id: 3 })
            .unwrap();
        assert_eq!(seats(&lobby), [Some(1), Some(3)]);
        assert_eq!(lobby.spectators, [2]);
    }

    #[test]
    fn moving_between_slots_swaps_the_occupants() {
        let mut lobby = lobby(4, 4, 2);
        give_to_bot(&mut lobby, 3).unwrap();
        assert_eq!(lobby.take_slot(1, 3), Ok(true));
        assert_eq!(lobby.take_slot(1, 3), Ok(false));
        lobby
            .assign_slot(3, SlotAssignTarget::Human { client_id: 1 })
            .unwrap();
        assert_eq!(seats(&lobby), [None, Some(2), None, Some(1)]);
        assert!(matches!(lobby.slots[0].occupant, Occupant::Bot { .. }));
        assert_eq!(lobby.take_slot(1, 1).unwrap_err().code, "slot_taken");
        assert_eq!(lobby.take_slot(1, 4).unwrap_err().code, "invalid_slot");
    }

    #[test]
    fn a_leaving_host_is_replaced_by_a_player_before_a_spectator() {
        let mut lobby = lobby(3, 4, 3);
        lobby.spectate(2).unwrap();
        lobby.leave(1);
        assert_eq!(lobby.host, Some(3));
        lobby.leave(3);
        assert_eq!(lobby.host, Some(2));
        lobby.leave(2);
        assert_eq!(lobby.members().count(), 0);
    }

    #[test]
    fn a_match_needs_two_teams() {
        let mut lobby = lobby(4, 4, 2); // both on team 0
        assert_eq!(lobby.starting_slots().unwrap_err().code, "cannot_start");
        lobby.take_slot(2, 2).unwrap();
        assert_eq!(lobby.starting_slots().unwrap().len(), 2);
    }
}
