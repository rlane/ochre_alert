import { saveMpSession, type SavedMultiplayerSession } from '../net/mpSessionStorage';
import type { NetClientCallbacks } from '../net/netClient';
import { NET_IMPACT_BUILDING_COLLAPSE, NET_IMPACT_UNIT_DEATH } from '../net/netProtocol';
import { getTeamPrimaryHex } from '../renderer/palette';
import type { Game } from './game';

/** What the client does when the server says something. */
export function serverEventHandlers(game: Game): NetClientCallbacks {
  return { ...lobbyEvents(game), ...matchEvents(game), ...effectEvents(game) };
}

function lobbyEvents(game: Game): NetClientCallbacks {
  return {
    onPhaseChange: (phase, detail) => game.hud.setConnectionBanner(phase, detail),
    onServerStatus: (status) => game.lobby.setServerStatus(status),
    onIncompatibleServer: (message, wasInMatch) => {
      if (wasInMatch && !game.lobby.visible) game.lobby.open('join');
      game.lobby.showLobbyError(message);
    },
    onOtherVersionIsDefault: () => void game.offerUpdate(),
    onLobbyList: (list) => game.lobby.updateLobbyList(list),
    onLobbyDetail: (detail) => game.lobby.updateLobbyDetail(detail),
    onLobbyLeft: (left) => game.lobby.handleLobbyLeft(left),
    onMatchSession: (session) => {
      const saved: SavedMultiplayerSession = {
        serverHost: game.lobby.getServerHost(),
        matchId: session.match_id,
        matchName: session.match_name,
        reconnectToken: session.reconnect_token,
        playerId: session.player_id,
        teamId: session.team_id,
        commanderName: game.lobby.getCommanderName(),
        isSpectator: session.is_spectator,
        build: game.sim.getGitCommit() ?? undefined,
        savedAt: Date.now(),
      };
      saveMpSession(saved);
      game.lobby.setSavedSession(saved);
    },
    onLobbyError: (err) => {
      if (err.code !== 'rejoin_failed') {
        game.lobby.showLobbyError(err.message);
        if (err.code === 'draining') void game.offerUpdate();
        return;
      }
      const message = err.message || 'Unable to rejoin match.';
      game.session.forgetServerMatch();
      game.hud.setConnectionBanner('DISCONNECTED');
      if (!game.lobby.visible) game.lobby.open('join');
      game.lobby.showLobbyError(message);
      game.hud.showToast(message, 'warn');
    },
  };
}

function matchEvents(game: Game): NetClientCallbacks {
  const { sim } = game;
  return {
    onMatchStart: (start) => game.session.joinServerMatch(start),
    onBaseline: () => game.sceneRenderer.forgetTrackedBuildings(),
    onEconomy: (economy) => {
      Object.assign(sim.telemetry, economy);
    },
    onProductionQueues: (queues) => {
      sim.buildingQueues.clear();
      for (const [buildingId, items] of queues) sim.buildingQueues.set(buildingId, items);
    },
    onBotThought: (thought) => game.showLiveThought(thought),
    onMatchEnded: (winnerTeam) => game.session.endServerMatch(winnerTeam),
  };
}

function effectEvents(game: Game): NetClientCallbacks {
  const { sim, sfx, sceneRenderer } = game;
  const { effects, vfx } = sceneRenderer;
  return {
    onShotFx: (fx) => {
      if (document.hidden) return;
      effects.playShot(fx.x0, fx.y0, fx.z0, fx.x1, fx.y1, fx.z1, fx.kind, fx.teamId);
    },
    onImpact: (imp) => {
      if (imp.kind === NET_IMPACT_UNIT_DEATH) {
        // Runs even while hidden: it also clears the dead unit's fog ghost.
        effects.playUnitDeath(imp.x, imp.y, imp.z, imp.flags);
        return;
      }
      if (document.hidden) return;
      if (imp.kind === NET_IMPACT_BUILDING_COLLAPSE) {
        effects.playBuildingCollapse(imp.x, imp.y, imp.z, imp.radius, imp.flags >> 1);
      } else {
        effects.playImpact(imp.x, imp.y, imp.z, imp.kind, imp.radius);
      }
    },
    onArtilleryFlare: (flare) => {
      if (document.hidden) return;
      effects.playArtilleryFlare(flare.x, flare.y, flare.z, flare.strikeKind === 1);
      game.input.recordTacticalAlert(flare.x, flare.z);
    },
    onNoise: (noise) => {
      if (!document.hidden) effects.playNoise(noise.x, noise.z, noise.kind);
    },
    onBazookaLaserFx: (fx) => {
      if (!document.hidden) {
        effects.playBazookaLaser(fx.x0, fx.y0, fx.z0, fx.x1, fx.y1, fx.z1, fx.progress);
      }
    },
    onCreditPopup: (popup) => {
      if (document.hidden || popup.amount <= 0) return;
      const isForTeam = popup.playerId === 255 && popup.teamId === sim.localTeamId;
      if (popup.playerId === sim.localPlayerId || isForTeam) {
        vfx.credits.spawn(popup.x, popup.y, popup.z, popup.amount);
      }
    },
    onTacticalAlert: (alert) => {
      if (
        alert.teamId === sim.localTeamId &&
        (alert.playerId === sim.localPlayerId || alert.playerId === 255)
      ) {
        game.input.recordTacticalAlert(alert.x, alert.z);
      }
    },
    onTeamPing: (ping) => {
      vfx.marks.addPing(ping.x, ping.z, ping.kind);
      game.input.recordTacticalAlert(ping.x, ping.z);
      if (ping.playerId !== sim.localPlayerId) sfx.playUi('ping');
    },
    onTeamDraw: (draw) => vfx.marks.addDrawing(draw.coords, getTeamPrimaryHex(draw.teamId)),
  };
}
