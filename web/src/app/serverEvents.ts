import {
  ARTILLERY_IMPACT_DELAY_SEC,
  ProjectileKind,
  SMOKE_IMPACT_DELAY_SEC,
} from '../bridge/abi';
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
        savedAt: Date.now(),
      };
      saveMpSession(saved);
      game.lobby.setSavedSession(saved);
    },
    onLobbyError: (err) => {
      if (err.code !== 'rejoin_failed') {
        game.lobby.showLobbyError(err.message);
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
    onMatchEnded: (winnerTeam) => game.session.endServerMatch(winnerTeam),
  };
}

function effectEvents(game: Game): NetClientCallbacks {
  const { sim, sfx, sceneRenderer } = game;
  const { vfx } = sceneRenderer;
  return {
    onShotFx: (fx) => {
      if (document.hidden) return;
      vfx.spawnFlyingTracer(
        fx.x0,
        fx.y0,
        fx.z0,
        fx.x1,
        fx.y1,
        fx.z1,
        fx.kind === ProjectileKind.HeliGunTracer,
        fx.teamId
      );
      vfx.spawnMuzzleFlash(fx.x0, fx.y0, fx.z0, 0.38, 0xfff3bf);
      sfx.playWorld('rifle', fx.x0, fx.z0, 0.85);
    },
    onImpact: (imp) => {
      if (imp.kind === NET_IMPACT_UNIT_DEATH) {
        // Runs even while hidden: it also clears the dead unit's fog ghost.
        sceneRenderer.playUnitDeathFx(imp.x, imp.y, imp.z, imp.flags);
        return;
      }
      if (document.hidden) return;
      if (imp.kind === NET_IMPACT_BUILDING_COLLAPSE) {
        sceneRenderer.playBuildingCollapseFx(imp.x, imp.y, imp.z, imp.radius, imp.flags >> 1);
      } else {
        sceneRenderer.playImpactFx(imp.x, imp.y, imp.z, imp.kind, imp.radius);
      }
    },
    onArtilleryFlare: (flare) => {
      if (document.hidden) return;
      const isSmoke = flare.strikeKind === 1;
      sceneRenderer.playArtilleryFlareFx(
        flare.x,
        flare.y,
        flare.z,
        flare.scatterRadius,
        isSmoke ? SMOKE_IMPACT_DELAY_SEC : ARTILLERY_IMPACT_DELAY_SEC,
        flare.isVisible,
        isSmoke
      );
      game.input.recordTacticalAlert(flare.x, flare.z);
    },
    onCreditPopup: (popup) => {
      if (document.hidden || popup.amount <= 0) return;
      const isForTeam = popup.playerId === 255 && popup.teamId === sim.localTeamId;
      if (popup.playerId === sim.localPlayerId || isForTeam) {
        vfx.spawnCreditPopup(popup.x, popup.y, popup.z, popup.amount);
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
      vfx.addPing(ping.x, ping.z, ping.kind);
      game.input.recordTacticalAlert(ping.x, ping.z);
      if (ping.playerId !== sim.localPlayerId) sfx.playUi('ping');
    },
    onTeamDraw: (draw) => vfx.addDrawStroke(draw.coords, getTeamPrimaryHex(draw.teamId)),
  };
}
