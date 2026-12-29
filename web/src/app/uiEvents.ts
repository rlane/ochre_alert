import { vars } from '../bridge/gameVars';
import type { InputCallbacks } from '../input/inputController';
import { defaultMapSizeForPlayers, pingKindToCode } from '../net/netProtocol';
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
    isUnitHidden: (unitIndex) => game.sceneRenderer.isUnitHidden(unitIndex),
    onTeamPing: (x, z, kind) => {
      vfx.marks.addPing(x, z, kind);
      game.input.recordTacticalAlert(x, z);
      if (netClient.phase === 'IN_MATCH') {
        netClient.sendTeamPing(x, z, kind);
      } else {
        sim.commands.mapPing(pingKindToCode(kind), x, z);
      }
      sfx.playUi('ping');
    },
    onTeamDrawStroke: (coords) => {
      vfx.marks.addDrawing(coords, getTeamPrimaryHex(sim.localTeamId));
      netClient.sendTeamDrawStroke(coords);
    },
    onOrderRipple: (x, z, attack) => {
      vfx.ripples.spawn(x, z, attack);
      sfx.playUi('orderConfirm');
    },
    onArtilleryCalled: (x, z) => {
      vfx.flares.spawn(x, sim.sampleHeight(x, z), z, vars.artillery.delay, false);
      sfx.playWorld('artilleryFlare', x, z, 1.15);
      game.input.recordTacticalAlert(x, z);
    },
    onSmokeCalled: (x, z) => {
      vfx.flares.spawn(x, sim.sampleHeight(x, z), z, vars.smoke.delay, true);
      sfx.playWorld('smokeFlare', x, z, 1.1);
      game.input.recordTacticalAlert(x, z);
    },
    onToast: (message, level) => game.hud.showToast(message, level),
    onTogglePause: () => {
      if (!game.session.isRestoring) void pause.set(!sim.isPaused);
    },
    onToggleHelp: () => game.hud.toggleHelp(),
    onOpenConsole: () => game.console.open(),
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
        void game.session.startSkirmish({
          seed: config.seed,
          playerCount: config.playerCount,
          teamCount: config.teamCount,
          botProfiles: config.botProfiles,
          mapWidth: config.mapWidth,
          mapHeight: config.mapHeight,
          aiDifficulty: config.aiDifficulty,
          mapId: config.mapId,
          layout: config.layout,
          allowCheats: config.allowCheats,
        });
      }
    },

    onEnsureServerConnected: (host) => netClient.connectLobbyServer(resolveGameServerUrl(host)),
    onStopServerAutoConnect: () => netClient.stopLobbyAutoConnect(),
    onCreateMatch: (matchName, maxPlayers, commanderName, mapSeed) => {
      game.session.forgetSavedSession();
      netClient.sendLobbyJson({
        type: 'create_match',
        match_name: matchName,
        max_players: maxPlayers,
        commander_name: commanderName,
        map_seed: mapSeed,
        // The host can change it in the lobby.
        map_size: defaultMapSizeForPlayers(maxPlayers),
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
    onLeaveMatch: () => void game.session.leaveToLobby(),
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
      void game.session.playReplay();
    },
    onLoadReplayFile: (file) => {
      void replay.loadFile(file).then((ok) => {
        if (ok) {
          void game.session.playReplay();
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
    onRewind: () => void game.session.rewindTicks(600),
    onToggleMute: () => sfx.toggleMute(),
    onLeaveReconnectingMatch: () => {
      game.session.leaveServerMatch();
      game.hud.setConnectionBanner('DISCONNECTED');
      game.lobby.open('join');
    },
  };
}
