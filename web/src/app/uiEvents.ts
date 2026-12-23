import {
  ARTILLERY_IMPACT_DELAY_SEC,
  ARTILLERY_SHROUD_RADIUS,
  ARTILLERY_VISIBLE_RADIUS,
  SMOKE_IMPACT_DELAY_SEC,
  SMOKE_SHROUD_RADIUS,
  SMOKE_VISIBLE_RADIUS,
} from '../bridge/abi';
import type { InputCallbacks } from '../input/inputController';
import { pingKindToCode } from '../net/netProtocol';
import { resolveGameServerUrl } from '../net/serverUrl';
import { getTeamPrimaryHex } from '../renderer/palette';
import type { HudCallbacks } from '../ui/hud';
import type { LobbyModalCallbacks } from '../ui/lobbyModal';
import type { Game } from './game';

/** What happens on input to the map and on hotkeys, apart from the orders themselves. */
export function inputHandlers(game: Game): InputCallbacks {
  const { sim, sfx, netClient, pause } = game;
  const { vfx } = game.sceneRenderer;
  return {
    onTeamPing: (x, z, kind) => {
      vfx.addPing(x, z, kind);
      game.input.recordTacticalAlert(x, z);
      if (netClient.phase === 'IN_MATCH') {
        netClient.sendTeamPing(x, z, kind);
      } else {
        sim.commands.mapPing(pingKindToCode(kind), x, z);
      }
      sfx.playUi('ping');
    },
    onTeamDrawStroke: (coords) => {
      vfx.addDrawStroke(coords, getTeamPrimaryHex(sim.localTeamId));
      netClient.sendTeamDrawStroke(coords);
    },
    onOrderRipple: (x, z, attack) => {
      vfx.spawnOrderRipple(x, z, attack);
      sfx.playUi('orderConfirm');
    },
    onArtilleryCalled: (x, z, isVisible) => {
      const radius = isVisible ? ARTILLERY_VISIBLE_RADIUS : ARTILLERY_SHROUD_RADIUS;
      const y = sim.sampleHeight(x, z);
      vfx.spawnArtilleryFlare(x, y, z, radius, ARTILLERY_IMPACT_DELAY_SEC, isVisible, false);
      sfx.playWorld('artilleryFlare', x, z, 1.15);
      game.input.recordTacticalAlert(x, z);
    },
    onSmokeCalled: (x, z, isVisible) => {
      const radius = isVisible ? SMOKE_VISIBLE_RADIUS : SMOKE_SHROUD_RADIUS;
      const y = sim.sampleHeight(x, z);
      vfx.spawnArtilleryFlare(x, y, z, radius, SMOKE_IMPACT_DELAY_SEC, isVisible, true);
      sfx.playWorld('smokeFlare', x, z, 1.1);
      game.input.recordTacticalAlert(x, z);
    },
    onToast: (message, level) => game.hud.showToast(message, level),
    onTogglePause: () => void pause.set(!sim.isPaused),
    onToggleHelp: () => game.hud.toggleHelp(),
    onCloseHelp: () => game.hud.closeHelp(),
    isHelpOpen: () => game.hud.isHelpOpen(),
    isModalOpen: () => game.bugReports.isOpen || game.lobby.visible,
    onDownloadPerfStats: () => void game.perf.download(),
    onSaveBugReport: () => void game.bugReports.openDialog(),
  };
}

export function lobbyHandlers(game: Game): LobbyModalCallbacks {
  const { netClient, replay, sim } = game;
  return {
    onStartSkirmish: (config) => {
      if (config.isBenchmark) {
        void game.session.startBenchmark(config.seed, config.benchmarkUnits);
      } else {
        const { seed, playerCount, teamCount, botProfiles, mapWidth, mapHeight, aiDifficulty } =
          config;
        void game.session.startSkirmish({
          seed,
          playerCount,
          teamCount,
          botProfiles,
          mapWidth,
          mapHeight,
          aiDifficulty,
        });
      }
    },

    onEnsureServerConnected: (host) => netClient.connectLobbyServer(resolveGameServerUrl(host)),
    onStopServerAutoConnect: () => netClient.stopLobbyAutoConnect(),
    onCreateMatch: (matchName, maxPlayers, commanderName, mapSeed, mapSize) => {
      game.session.forgetSavedSession();
      netClient.sendLobbyJson({
        type: 'create_match',
        match_name: matchName,
        max_players: maxPlayers,
        commander_name: commanderName,
        map_seed: mapSeed,
        map_size: mapSize,
      });
    },
    onJoinLobby: (matchId, commanderName) => {
      game.session.forgetSavedSession();
      netClient.sendLobbyJson({
        type: 'join_lobby',
        match_id: matchId,
        commander_name: commanderName,
      });
    },
    onLeaveLobby: () => netClient.sendLobbyJson({ type: 'leave_lobby' }),
    onUpdateLobbySettings: (settings) =>
      netClient.sendLobbyJson({ type: 'update_lobby_settings', ...settings }),
    onAssignSlot: (slotIndex, occupant) =>
      netClient.sendLobbyJson({ type: 'assign_slot', slot_index: slotIndex, occupant }),
    onTakeSlot: (slotIndex) => netClient.sendLobbyJson({ type: 'take_slot', slot_index: slotIndex }),
    onSpectateLobby: () => netClient.sendLobbyJson({ type: 'spectate' }),
    onStartHostedMatch: () => netClient.sendLobbyJson({ type: 'start_match' }),
    onRejoinMatch: (session) =>
      netClient.rejoinMatch(
        resolveGameServerUrl(session.serverHost),
        session.matchId,
        session.reconnectToken,
        game.lobby.getCommanderName(),
        session.matchName
      ),
    onDismissSavedSession: () => game.session.forgetSavedSession(),

    onStartLocalReplay: () => {
      if (replay.totalKeyframes === 0) replay.captureKeyframe(sim.views);
      replay.scrubTo(0);
      game.session.playReplay();
    },
    onLoadReplayFile: (file) => {
      void replay.loadFile(file).then((ok) => {
        if (ok) {
          game.session.playReplay();
        } else {
          game.hud.showToast(`${file.name} is not a replay this viewer can play`, 'warn');
          game.lobby.open('replay');
        }
      });
    },
    onLoadScenario: (name) => void game.session.loadScenario(name),
    onLoadCheckpointFile: (file) =>
      void file.arrayBuffer().then((buf) => game.session.loadCheckpoint(new Uint8Array(buf))),
    onLoadBugReportFile: (file) => game.bugReports.loadFile(file),
  };
}

export function hudHandlers(game: Game): HudCallbacks {
  const { netClient, replay, sceneRenderer, sfx, sim } = game;
  return {
    onOpenLobby: () => {
      game.lobby.updateReplayCount(replay.totalKeyframes);
      game.lobby.open();
    },
    onSpectatorViewChange: (view) => {
      sceneRenderer.forgetTrackedBuildings();
      sceneRenderer.omniscientView = view === 'omniscient';
      if (view !== 'omniscient') sim.localTeamId = view;
      if (netClient.phase === 'IN_MATCH') {
        netClient.sendSetSpectatorView(view === 'omniscient' ? 255 : view);
      }
    },
    onExitReplay: () => {
      replay.playing = false;
      void game.session.startSkirmish({ seed: 1337, playerCount: 2, teamCount: 2 });
    },
    onRematch: () => void game.session.rematch(),
    onToggleMute: () => sfx.toggleMute(),
    onLeaveReconnectingMatch: () => {
      game.session.leaveServerMatch();
      game.hud.setConnectionBanner('DISCONNECTED');
      game.lobby.open('join');
    },
  };
}
