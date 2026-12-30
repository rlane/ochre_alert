import './styles.css';
import { Game, type GameDom } from './app/game';
import { initMenuBackdrop } from './app/matchSession';
import { createTestHooks } from './app/testHooks';
import { installClientDiagnostics } from './bridge/clientDiagnostics';
import { SimBridge } from './bridge/simBridge';
import { getEnvLabel } from './buildInfo';
import { showLoadFailure } from './ui/loadFailure';

installClientDiagnostics();

function findDom(): GameDom {
  const canvas = document.getElementById('viewport') as HTMLCanvasElement | null;
  const selectionBox = document.getElementById('selection-box') as HTMLDivElement | null;
  const hudRoot = document.getElementById('hud-root') as HTMLDivElement | null;
  const appRoot = document.getElementById('app') as HTMLDivElement | null;
  if (!canvas || !selectionBox || !hudRoot || !appRoot) {
    throw new Error('Missing required DOM mount elements');
  }
  return { canvas, selectionBox, hudRoot, appRoot };
}

async function bootstrap(): Promise<void> {
  const envLabel = getEnvLabel();
  if (envLabel) {
    document.title = `Ochre Alert [${envLabel.toUpperCase()}]`;
  }
  const dom = findDom();
  const sim = new SimBridge();
  try {
    await initMenuBackdrop(sim);
  } catch (err) {
    showLoadFailure(dom.appRoot, err);
    throw err;
  }

  const game = new Game(dom, sim);
  await game.start();
  window.__RTS__ = createTestHooks(game);
}

bootstrap().catch((err) => {
  console.error('Startup failed:', err);
});
