//! The lobby protocol (`0x0B` / `0x8A` JSON): from the list of lobbies to the start of a match,
//! and back into a running one. [`Lobby`] has the rules; this connects them to clients.

use rts_proto::{map_type_to_map_id, ClientLobbyMsg, ServerLobbyMsg};

use crate::core::{random_u64, Match, ServerCore};
use crate::lobby::{Lobby, LobbyError, LobbyUpdate, NewLobby};
use crate::running_match::RunningMatch;
use crate::stats_log::{LobbyCloseReason, LobbyRejectReason, MatchStartLog};

type LobbyResult<T = ()> = Result<T, LobbyError>;

impl ServerCore {
    pub(crate) fn handle_lobby_json(&mut self, conn_id: u64, json: &str) {
        let result = ClientLobbyMsg::from_json(json)
            .map_err(|err| {
                LobbyError::new("invalid_request", format!("malformed lobby json: {err}"))
            })
            .and_then(|request| self.handle_lobby_request(conn_id, request));
        if let Err(LobbyError { code, message }) = result {
            self.send_lobby_error(conn_id, code, message);
        }
    }

    pub(crate) fn send_lobby_error(&self, conn_id: u64, code: &str, message: String) {
        let code = code.to_string();
        self.send_lobby(conn_id, &ServerLobbyMsg::LobbyError { code, message });
    }

    fn handle_lobby_request(&mut self, conn_id: u64, request: ClientLobbyMsg) -> LobbyResult {
        match request {
            ClientLobbyMsg::ListLobbies => self.send_lobby_list(conn_id),
            ClientLobbyMsg::CreateMatch {
                match_name,
                max_players,
                commander_name,
                map_seed,
                team_count,
                map_type,
                map_size,
                ai_difficulty,
            } => {
                let new = NewLobby {
                    match_name,
                    max_players,
                    commander_name,
                    map_seed: map_seed.unwrap_or_else(|| random_u64() % 999_999_999 + 1),
                    team_count,
                    map_type,
                    map_size,
                    ai_difficulty,
                    unit_cap_per_player: self.config.unit_cap_per_player,
                };
                self.create_match(conn_id, new)?;
            }
            ClientLobbyMsg::JoinLobby {
                match_id,
                commander_name,
            } => self.join_lobby(conn_id, match_id, &commander_name)?,
            ClientLobbyMsg::LeaveLobby => {
                let Some(match_id) = self.match_of(conn_id) else {
                    return Ok(());
                };
                if !matches!(self.matches.get(&match_id), Some(Match::Lobby(_))) {
                    return Err(LobbyError::new(
                        "invalid_request",
                        "cannot leave lobby after match start",
                    ));
                }
                self.leave_lobby(conn_id, match_id);
                let reason = "left".to_string();
                self.send_lobby(conn_id, &ServerLobbyMsg::LobbyLeft { match_id, reason });
                self.broadcast_lobby_list();
            }
            ClientLobbyMsg::UpdateLobbySettings {
                map_seed,
                team_count,
                map_type,
                map_size,
                match_name,
                ai_difficulty,
            } => {
                let lobby = self.lobby_of(conn_id)?;
                lobby.require_host(conn_id)?;
                lobby.update(LobbyUpdate {
                    map_seed,
                    team_count,
                    map_type,
                    map_size,
                    match_name,
                    ai_difficulty,
                });
                let match_id = lobby.info.match_id;
                self.prepare_layout(match_id);
                self.broadcast_lobby_detail(conn_id);
                self.broadcast_lobby_list();
            }
            ClientLobbyMsg::AssignSlot {
                slot_index,
                occupant,
            } => {
                let lobby = self.lobby_of(conn_id)?;
                lobby.require_host(conn_id)?;
                lobby.assign_slot(slot_index, occupant)?;
                self.broadcast_lobby_detail(conn_id);
            }
            ClientLobbyMsg::TakeSlot { slot_index } => {
                if self.lobby_of(conn_id)?.take_slot(conn_id, slot_index)? {
                    self.broadcast_lobby_detail(conn_id);
                }
            }
            ClientLobbyMsg::Spectate => {
                if self.lobby_of(conn_id)?.spectate(conn_id)? {
                    self.broadcast_lobby_detail(conn_id);
                }
            }
            ClientLobbyMsg::StartMatch => self.start_match(conn_id)?,
            ClientLobbyMsg::RejoinMatch {
                match_id,
                reconnect_token,
                commander_name: _,
            } => self.rejoin_match(conn_id, match_id, &reconnect_token)?,
        }
        Ok(())
    }

    fn create_match(&mut self, conn_id: u64, new: NewLobby) -> LobbyResult {
        if self.is_draining {
            self.stats.log_lobby_rejected(
                LobbyRejectReason::Draining,
                self.config.max_matches.max(1),
                self.open_lobby_count(),
                self.running_match_count(),
                self.connections.len(),
            );
            return Err(LobbyError::new(
                "draining",
                "A new version of the game is out. Update to host a match.",
            ));
        }
        self.leave_for_another_lobby(conn_id)?;
        let spectators = self.config.max_spectators;
        let allow_dev_maps = self.config.is_dev_server();
        let Some(match_id) =
            self.add_lobby(|id| Lobby::hosted(id, conn_id, new, spectators, allow_dev_maps))
        else {
            let limit = self.config.max_matches.max(1);
            self.stats.log_lobby_rejected(
                LobbyRejectReason::ServerFull,
                limit,
                self.open_lobby_count(),
                self.running_match_count(),
                self.connections.len(),
            );
            return Err(LobbyError::new(
                "server_full",
                format!("Server has reached maximum concurrent matches ({limit})"),
            ));
        };
        self.prepare_layout(match_id);
        self.enter_match(conn_id, match_id);
        self.broadcast_lobby_detail(conn_id);
        self.broadcast_lobby_list();
        Ok(())
    }

    fn join_lobby(&mut self, conn_id: u64, match_id: u32, name: &str) -> LobbyResult {
        if self.match_of(conn_id) == Some(match_id) {
            self.broadcast_lobby_detail(conn_id);
            return Ok(());
        }
        self.leave_for_another_lobby(conn_id)?;
        match self.matches.get_mut(&match_id) {
            Some(Match::Lobby(lobby)) => lobby.join(conn_id, name)?,
            Some(Match::Running(_)) => {
                let reason = "match has already started";
                return Err(LobbyError::new("already_started", reason));
            }
            None => return Err(LobbyError::new("not_found", "match not found")),
        }
        self.enter_match(conn_id, match_id);
        self.broadcast_lobby_detail(conn_id);
        self.broadcast_lobby_list();
        Ok(())
    }

    /// Starts the match of its host, now or as soon as the map layout is finished.
    pub(crate) fn start_match(&mut self, conn_id: u64) -> LobbyResult {
        let lobby = self.lobby_of(conn_id)?;
        lobby.require_host(conn_id)?;
        lobby.starting_slots()?;
        let match_id = lobby.info.match_id;
        if !self.is_layout_ready(match_id, conn_id) {
            return Ok(());
        }
        let Some(Match::Lobby(lobby)) = self.matches.remove(&match_id) else {
            unreachable!("lobby_of found the lobby");
        };
        let lobby_wait_secs = lobby.created_at.elapsed().as_secs_f64();
        let world = {
            let worlds = self.shared.worlds.read().expect("worlds rwlock");
            worlds.get(&match_id).cloned().unwrap_or_default()
        };
        let config = self.config.clone();
        let started = RunningMatch::start(&lobby, world, &config, random_u64);
        let mut running = match started {
            Ok(running) => running,
            Err(err) => {
                self.matches.insert(match_id, Match::Lobby(lobby));
                return Err(err);
            }
        };
        if let Some(store) = &mut self.replay_store {
            running.save_replay(store.open(match_id));
        }
        let everyone: Vec<usize> = (0..running.sessions.len()).collect();
        let welcome = running.welcome(&everyone);
        let bot_profiles = running.bot_profiles();
        let map_id = map_type_to_map_id(&running.info.map_type).id();
        let map_size = running.info.map_size();
        let map_width = running.info.settings.map_width;
        let map_height = running.info.settings.map_height;
        let seed = running.info.settings.map_seed;
        let teams = running.info.settings.team_count;
        let players = running.roster.len();
        let humans = running.human_player_count();
        let bots = running.bot_count();
        let spectators = running.spectator_count();
        let ai_difficulty = running.info.settings.ai_difficulty;
        {
            let mut metrics = self.shared.metrics();
            metrics.match_started = true;
            metrics.active_bot_profiles = bot_profiles.clone();
        }
        self.matches
            .insert(match_id, Match::Running(Box::new(running)));
        self.stats.log_match_started(MatchStartLog {
            match_id,
            map_id,
            map_size: &map_size,
            map_width,
            map_height,
            seed,
            teams,
            players,
            humans,
            bots,
            spectators,
            ai_difficulty,
            bot_profiles: &bot_profiles,
            lobby_wait_secs,
            running_matches: self.running_match_count(),
            open_lobbies: self.open_lobby_count(),
            connections: self.connections.len(),
        });
        self.send_to_sessions(match_id, welcome);
        self.broadcast_lobby_list();
        Ok(())
    }

    fn rejoin_match(&mut self, conn_id: u64, match_id: u32, token: &str) -> LobbyResult {
        let fail = |reason: &str| LobbyError::new("rejoin_failed", reason);
        let token: u64 = token
            .trim()
            .parse()
            .map_err(|_| fail("invalid reconnect token"))?;
        let current = self.match_of(conn_id);
        if current.is_some_and(|id| matches!(self.matches.get(&id), Some(Match::Running(_)))) {
            return Err(fail("already connected to an active match"));
        }
        let index = match self.matches.get(&match_id) {
            None => return Err(fail("match no longer exists or has expired")),
            Some(Match::Lobby(_)) => return Err(fail("match has not started yet")),
            Some(Match::Running(running)) => running
                .session_by_token(token)
                .ok_or_else(|| fail("invalid reconnect token for this match"))?,
        };
        // Leave an open lobby only now that the rejoin is sure to succeed.
        self.leave_for_another_lobby(conn_id)?;

        let running = self.running_mut(match_id).expect("found above");
        let superseded = running.reconnect(index, conn_id);
        let viewer = running.sessions[index].viewer;
        let tick = running.current_tick();
        let match_reconnects = running.reconnects;
        let welcome = running.welcome(&[index]);
        if let Some(old) = superseded {
            self.connections.remove(&old); // This also closes the socket.
        }
        self.enter_match(conn_id, match_id);
        self.shared.metrics().reconnects_completed += 1;
        self.stats.log_match_rejoined(
            match_id,
            (!viewer.is_spectator()).then_some(viewer.player_id()),
            viewer.is_spectator(),
            tick,
            superseded.is_some(),
            match_reconnects,
        );
        self.send_to_sessions(match_id, welcome);
        self.broadcast_lobby_list();
        Ok(())
    }

    /// The open lobby that a client is in.
    fn lobby_of(&mut self, conn_id: u64) -> LobbyResult<&mut Lobby> {
        let Some(match_id) = self.match_of(conn_id) else {
            return Err(LobbyError::new("not_found", "not currently in a lobby"));
        };
        match self.matches.get_mut(&match_id) {
            Some(Match::Lobby(lobby)) => Ok(lobby),
            Some(Match::Running(_)) => {
                let reason = "match has already started";
                Err(LobbyError::new("already_started", reason))
            }
            None => Err(LobbyError::new("not_found", "lobby no longer exists")),
        }
    }

    fn enter_match(&mut self, conn_id: u64, match_id: u32) {
        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.match_id = Some(match_id);
        }
    }

    /// Frees a client from its open lobby, if any. Fails if it is in a running match.
    fn leave_for_another_lobby(&mut self, conn_id: u64) -> LobbyResult {
        let Some(match_id) = self.match_of(conn_id) else {
            return Ok(());
        };
        if let Some(Match::Running(_)) = self.matches.get(&match_id) {
            return Err(LobbyError::already_in_match());
        }
        self.leave_lobby(conn_id, match_id);
        self.broadcast_lobby_list();
        Ok(())
    }

    /// Takes a client out of an open lobby, and closes the lobby if nobody is left.
    pub(crate) fn leave_lobby(&mut self, conn_id: u64, match_id: u32) {
        let Some(Match::Lobby(lobby)) = self.matches.get_mut(&match_id) else {
            return;
        };
        lobby.leave(conn_id);
        let other = lobby.members().next();
        if let Some(conn) = self.connections.get_mut(&conn_id) {
            conn.match_id = None;
        }
        match other {
            Some(other) => self.broadcast_lobby_detail(other),
            None => self.close_lobby(match_id, LobbyCloseReason::Empty),
        }
    }

    /// Shows everyone in the open lobby of `member` what it looks like now.
    fn broadcast_lobby_detail(&self, member: u64) {
        let lobby = self.match_of(member).and_then(|id| self.matches.get(&id));
        if let Some(Match::Lobby(lobby)) = lobby {
            for conn_id in lobby.members() {
                self.send_lobby(conn_id, &lobby.detail_for(conn_id));
            }
        }
    }
}
