export const UnitKind = {
  Engineer: 0,
  Infantry: 1,
  Tank: 2,
  Helicopter: 3,
};

export const UnitFlags = {
  Alive: 0x0001,
  Moving: 0x0002,
  Shooting: 0x0004,
  Fortifying: 0x0008,
  Fortified: 0x0010,
  Stealth: 0x0020,
  Revealed: 0x0040,
  Garrisoned: 0x0080,
  Selected: 0x0100,
  LowAmmo: 0x0200,
  Working: 0x0400,
};

export const BuildingKind = {
  Barracks: 0,
  Factory: 1,
  Helipad: 2,
  CivilianSmall: 3,
  CivilianLarge: 4,
};

export const BuildingFlags = {
  Alive: 0x0001,
  UnderConstruction: 0x0002,
  Producing: 0x0004,
  ReloadingHeli: 0x0008,
  Ruined: 0x0010,
  Selected: 0x0020,
};

export function createSliceResult(sliceId, viewport) {
  return {
    sliceId,
    viewport: `${viewport.width}x${viewport.height}`,
    passed: true,
    findings: [], // { severity: 'P0'|'P1'|'P2', owner: '@rust-sim'|'@web-frontend', code, message, metrics }
    metrics: {},
    screenshots: [],
    filmstrips: [],
  };
}

export function addFinding(result, severity, owner, code, message, metrics = undefined) {
  result.findings.push({ severity, owner, code, message, ...(metrics ? { metrics } : {}) });
  if (severity === 'P0' || severity === 'P1') {
    result.passed = false;
  }
}

export async function checkEnvironment(session, headers, result) {
  const status = await session.page.evaluate(() => window.__RTS__.getStatus());
  const webgl = await session.getWebGlDiagnostics();

  result.metrics.boot = {
    coop: headers?.coop ?? null,
    coep: headers?.coep ?? null,
    crossOriginIsolated: status.crossOriginIsolated,
    sharedArrayBuffer: status.sharedArrayBuffer,
    linearMemoryShared: status.linearMemoryShared,
    dataSource: status.dataSource,
    parallelEnabled: status.parallelEnabled,
    webgl,
  };

  if (headers && (headers.coop !== 'same-origin' || headers.coep !== 'require-corp')) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'COOP_COEP_MISSING',
      `Preview server headers invalid: COOP=${headers.coop}, COEP=${headers.coep}`
    );
  }
  if (!status.crossOriginIsolated || !status.sharedArrayBuffer) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'SAB_UNAVAILABLE',
      `SharedArrayBuffer inactive: crossOriginIsolated=${status.crossOriginIsolated}, SAB=${status.sharedArrayBuffer}`
    );
  }
  if (status.dataSource !== 'WASM_RAYON' || !status.parallelEnabled) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'WASM_RAYON_INACTIVE',
      `Expected WASM_RAYON + parallelEnabled=true, got dataSource=${status.dataSource}, parallelEnabled=${status.parallelEnabled}`
    );
  }
  if (!webgl.ok) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'WEBGL_ERROR',
      `WebGL error: ${JSON.stringify(webgl)}`
    );
  }
  return status;
}

export function checkRuntimeErrors(session, result) {
  result.metrics.errors = {
    consoleErrors: session.consoleErrors.length,
    pageErrors: session.pageErrors.length,
    failedRequests: session.failedRequests.length,
  };
  if (session.consoleErrors.length > 0) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'CONSOLE_ERRORS',
      `Console errors (${session.consoleErrors.length}): ${session.consoleErrors.slice(0, 3).join(' | ')}`
    );
  }
  if (session.pageErrors.length > 0) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'PAGE_ERRORS',
      `Uncaught page errors (${session.pageErrors.length}): ${session.pageErrors.slice(0, 3).join(' | ')}`
    );
  }
  if (session.failedRequests.length > 0) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'NETWORK_ERRORS',
      `Failed network requests (${session.failedRequests.length}): ${session.failedRequests.slice(0, 3).join(' | ')}`
    );
  }
}

export async function detectHooks(page) {
  return page.evaluate(() => {
    const r = window.__RTS__ || {};
    return {
      loadScenario: typeof r.loadScenario === 'function',
      loadCheckpoint: typeof r.loadCheckpoint === 'function',
      saveCheckpoint: typeof r.saveCheckpoint === 'function',
      setPaused: typeof r.setPaused === 'function',
      stepTicks: typeof r.stepTicks === 'function',
      getPathingTelemetry: typeof r.getPathingTelemetry === 'function',
      projectWorldToScreen: typeof r.projectWorldToScreen === 'function',
      screenToWorld: typeof r.screenToWorld === 'function',
      getHudLayoutAudit: typeof r.getHudLayoutAudit === 'function',
      getSelectedSummary: typeof r.getSelectedSummary === 'function',
      getVisibleEntitiesSample: typeof r.getVisibleEntitiesSample === 'function',
    };
  });
}

function pickNum(obj, keys, fallback = 0) {
  if (!obj || typeof obj !== 'object') return fallback;
  for (const k of keys) {
    if (typeof obj[k] === 'number' && Number.isFinite(obj[k])) return obj[k];
  }
  return fallback;
}

export function normalizePathingTelemetry(raw) {
  if (!raw || typeof raw !== 'object') return null;
  const severeCombined = pickNum(
    raw,
    ['severe_overlap_pairs', 'severeOverlapPairs', 'severe_overlaps', 'severeOverlaps'],
    0
  );
  const groundPairs = pickNum(
    raw,
    ['groundOverlapPairs', 'ground_overlap_pairs', 'groundOverlaps', 'ground_overlaps'],
    0
  );
  const airPairs = pickNum(
    raw,
    ['airOverlapPairs', 'air_overlap_pairs', 'airOverlaps', 'air_overlaps'],
    0
  );
  const severeGroundExplicit = pickNum(
    raw,
    [
      'severeGroundOverlapPairs',
      'severe_ground_overlap_pairs',
      'severeGroundOverlaps',
      'severe_ground_overlaps',
    ],
    -1
  );
  const severeAirExplicit = pickNum(
    raw,
    [
      'severeAirOverlapPairs',
      'severe_air_overlap_pairs',
      'severeAirOverlaps',
      'severe_air_overlaps',
    ],
    -1
  );

  const rawRatio = pickNum(raw, ['worst_overlap_ratio', 'worstOverlapRatio'], -1);
  const rawPen = pickNum(
    raw,
    ['worst_overlap_dist', 'worstOverlapDist', 'worstOverlapPenetration', 'worst_overlap_penetration'],
    0
  );
  // Rust PathingTelemetry reports worst_overlap_ratio = min(dist / combined_radius) where 1.0 = no overlap.
  const worstOverlapPenetration = rawRatio >= 0 ? Math.max(0, 1.0 - rawRatio) : rawPen;

  return {
    raw,
    tick: pickNum(raw, ['tick', 'simTick', 'sim_tick'], 0),
    totalUnits: pickNum(raw, ['unit_count', 'unitCount', 'totalUnits', 'total_units'], 0),
    movingUnits: pickNum(raw, ['moving_count', 'movingCount', 'movingUnits', 'moving_units'], 0),
    stuckMovingUnits: pickNum(
      raw,
      ['stuck_moving_count', 'stuckMovingCount', 'stuck_units', 'stuckUnits', 'stuckCount'],
      0
    ),
    headingJitterUnits: pickNum(
      raw,
      [
        'heading_jitter_count',
        'headingJitterCount',
        'headingJitterUnits',
        'heading_jitter_units',
        'headingFlips',
      ],
      0
    ),
    groundOverlapPairs: groundPairs,
    severeGroundOverlapPairs:
      severeGroundExplicit >= 0 ? severeGroundExplicit : groundPairs > 0 ? severeCombined : 0,
    airOverlapPairs: airPairs,
    severeAirOverlapPairs:
      severeAirExplicit >= 0
        ? severeAirExplicit
        : airPairs > 0 && groundPairs === 0
          ? severeCombined
          : 0,
    severeOverlapPairs: severeCombined,
    worstOverlapRatio: rawRatio >= 0 ? rawRatio : Math.max(0, 1.0 - rawPen),
    worstOverlapPenetration,
    minGroundNeighborDist: pickNum(
      raw,
      ['min_neighbor_dist', 'minNeighborDist', 'minGroundNeighborDist', 'min_ground_neighbor_dist'],
      999
    ),
    minAirNeighborDist: pickNum(
      raw,
      ['minAirNeighborDist', 'min_air_neighbor_dist', 'minAirSpacing', 'min_air_spacing'],
      999
    ),
    illegalTerrainCount: pickNum(
      raw,
      [
        'illegal_terrain_count',
        'illegalTerrainCount',
        'illegal_terrain_units',
        'illegalTerrainUnits',
      ],
      0
    ),
    buildingOverlapCount: pickNum(
      raw,
      [
        'building_overlap_count',
        'buildingOverlapCount',
        'building_overlap_units',
        'buildingOverlapUnits',
      ],
      0
    ),
    footprintTerrainViolations: pickNum(
      raw,
      ['footprint_terrain_violations', 'footprintTerrainViolations'],
      0
    ),
    footprintBuildingViolations: pickNum(
      raw,
      ['footprint_building_violations', 'footprintBuildingViolations'],
      0
    ),
    avgPathTortuosity: pickNum(raw, ['avg_path_tortuosity', 'avgPathTortuosity'], 1.0),
    angularThrashEvents: pickNum(raw, ['angular_thrash_events', 'angularThrashEvents'], 0),
    stutterTicks: pickNum(raw, ['stutter_ticks', 'stutterTicks'], 0),
    chokepointCrossings: pickNum(raw, ['chokepoint_crossings', 'chokepointCrossings'], 0),
    avgArrivalSpread: pickNum(
      raw,
      ['avg_arrival_spread', 'avgArrivalSpread', 'arrivalSpread', 'arrival_spread'],
      0
    ),
  };
}

export async function getPathingTelemetry(page) {
  const raw = await page.evaluate(async () => {
    if (!window.__RTS__?.getPathingTelemetry) return null;
    const res = await window.__RTS__.getPathingTelemetry();
    if (typeof res === 'string') {
      try {
        return JSON.parse(res);
      } catch {
        return { parseError: res };
      }
    }
    return res;
  });
  return normalizePathingTelemetry(raw);
}

export function auditPathingSample(sample, label, result, thresholds = {}) {
  if (!sample) return;
  const {
    maxStuckP0 = 5,
    maxStuckP1 = 2,
    maxJitterP1 = 4,
    maxSevereGroundP0 = 2,
    maxSevereGroundP1 = 0,
    maxGroundPairsP1 = 4,
    maxSevereAirP0 = 1,
    maxSevereAirP1 = 0,
    maxAirPairsP1 = 2,
    maxWorstPenetrationP0 = 0.75,
    maxWorstPenetrationP1 = 0.35,
    maxIllegalTerrainP0 = 0,
    maxBuildingOverlapP0 = 2,
    maxBuildingOverlapP1 = 0,
    maxFootprintTerrainP0 = 0,
    maxFootprintBuildingP0 = 0,
    checkMotionMetrics = false,
    maxTortuosityP0 = 3.2,
    maxTortuosityP1 = 2.2,
    maxThrashP0 = 20,
    maxThrashP1 = 8,
    maxStutterP1 = 80,
  } = thresholds;

  if (sample.footprintTerrainViolations > maxFootprintTerrainP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'FOOTPRINT_TERRAIN_VIOLATION',
      `[${label}] ${sample.footprintTerrainViolations} ground unit footprint perimeter points overhanging impassable terrain (Water/Cliff/Forest)`,
      sample
    );
  }
  if (sample.footprintBuildingViolations > maxFootprintBuildingP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'FOOTPRINT_BUILDING_VIOLATION',
      `[${label}] ${sample.footprintBuildingViolations} ground unit footprint perimeter points clipping into impassable buildings`,
      sample
    );
  }
  if (checkMotionMetrics) {
    if (sample.avgPathTortuosity > maxTortuosityP0) {
      addFinding(
        result,
        'P0',
        '@rust-sim',
        'PATH_TORTUOSITY_SEVERE',
        `[${label}] avg_path_tortuosity=${sample.avgPathTortuosity.toFixed(2)} (> ${maxTortuosityP0}) — units winding/looping badly`,
        sample
      );
    } else if (sample.avgPathTortuosity > maxTortuosityP1) {
      addFinding(
        result,
        'P1',
        '@rust-sim',
        'PATH_TORTUOSITY_HIGH',
        `[${label}] avg_path_tortuosity=${sample.avgPathTortuosity.toFixed(2)} (> ${maxTortuosityP1})`,
        sample
      );
    }
    if (sample.angularThrashEvents > maxThrashP0) {
      addFinding(
        result,
        'P0',
        '@rust-sim',
        'ANGULAR_THRASH_SEVERE',
        `[${label}] angular_thrash_events=${sample.angularThrashEvents} (> ${maxThrashP0}) — heavy heading reversals`,
        sample
      );
    } else if (sample.angularThrashEvents > maxThrashP1) {
      addFinding(
        result,
        'P1',
        '@rust-sim',
        'ANGULAR_THRASH_HIGH',
        `[${label}] angular_thrash_events=${sample.angularThrashEvents} (> ${maxThrashP1})`,
        sample
      );
    }
    if (sample.stutterTicks > maxStutterP1) {
      addFinding(
        result,
        'P1',
        '@rust-sim',
        'MOTION_STUTTER_HIGH',
        `[${label}] stutter_ticks=${sample.stutterTicks} (> ${maxStutterP1}) — stop-and-go transit stutter`,
        sample
      );
    }
  }

  if (sample.illegalTerrainCount > maxIllegalTerrainP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'ILLEGAL_TERRAIN',
      `[${label}] ${sample.illegalTerrainCount} units in illegal terrain (e.g. Tank in Forest/Water/Cliff)`,
      sample
    );
  }
  if (sample.severeGroundOverlapPairs > maxSevereGroundP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'SEVERE_GROUND_STACKING',
      `[${label}] ${sample.severeGroundOverlapPairs} severe ground unit overlaps (total pairs=${sample.groundOverlapPairs}, worstPen=${sample.worstOverlapPenetration.toFixed(2)})`,
      sample
    );
  } else if (sample.severeGroundOverlapPairs > maxSevereGroundP1 || sample.groundOverlapPairs > maxGroundPairsP1) {
    addFinding(
      result,
      'P1',
      '@rust-sim',
      'GROUND_BUNCHING',
      `[${label}] Ground bunching: severe=${sample.severeGroundOverlapPairs}, pairs=${sample.groundOverlapPairs}, worstPen=${sample.worstOverlapPenetration.toFixed(2)}`,
      sample
    );
  }

  if (sample.severeAirOverlapPairs > maxSevereAirP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'SEVERE_AIR_STACKING',
      `[${label}] ${sample.severeAirOverlapPairs} severe helicopter overlaps (pairs=${sample.airOverlapPairs})`,
      sample
    );
  } else if (sample.severeAirOverlapPairs > maxSevereAirP1 || sample.airOverlapPairs > maxAirPairsP1) {
    addFinding(
      result,
      'P1',
      '@rust-sim',
      'AIR_BUNCHING',
      `[${label}] Helicopter bunching: severe=${sample.severeAirOverlapPairs}, pairs=${sample.airOverlapPairs}`,
      sample
    );
  }

  if (sample.worstOverlapPenetration > maxWorstPenetrationP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'DEEP_UNIT_OVERLAP',
      `[${label}] Worst unit overlap penetration=${sample.worstOverlapPenetration.toFixed(2)} tiles (> ${maxWorstPenetrationP0})`,
      sample
    );
  } else if (sample.worstOverlapPenetration > maxWorstPenetrationP1) {
    addFinding(
      result,
      'P1',
      '@rust-sim',
      'MODERATE_UNIT_OVERLAP',
      `[${label}] Worst unit overlap penetration=${sample.worstOverlapPenetration.toFixed(2)} tiles (> ${maxWorstPenetrationP1})`,
      sample
    );
  }

  if (sample.stuckMovingUnits > maxStuckP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'UNITS_STUCK',
      `[${label}] ${sample.stuckMovingUnits}/${sample.movingUnits} moving units stuck`,
      sample
    );
  } else if (sample.stuckMovingUnits > maxStuckP1) {
    addFinding(
      result,
      'P1',
      '@rust-sim',
      'UNITS_STUCK_MINOR',
      `[${label}] ${sample.stuckMovingUnits}/${sample.movingUnits} moving units stuck`,
      sample
    );
  }

  if (sample.headingJitterUnits > maxJitterP1) {
    addFinding(
      result,
      'P1',
      '@rust-sim',
      'HEADING_JITTER',
      `[${label}] ${sample.headingJitterUnits} units exhibiting heading flip/oscillation jitter`,
      sample
    );
  }

  if (sample.buildingOverlapCount > maxBuildingOverlapP0) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'BUILDING_OVERLAP',
      `[${label}] ${sample.buildingOverlapCount} units overlapping impassable buildings`,
      sample
    );
  } else if (sample.buildingOverlapCount > maxBuildingOverlapP1) {
    addFinding(
      result,
      'P1',
      '@rust-sim',
      'BUILDING_OVERLAP_MINOR',
      `[${label}] ${sample.buildingOverlapCount} units slightly overlapping buildings`,
      sample
    );
  }
}

export async function stepAndRender(session, ticks, result = null) {
  const before = await session.page.evaluate(() => window.__RTS__?.getStatus?.()?.tick ?? 0);
  const after = await session.page.evaluate(async (n) => {
    if (window.__RTS__?.stepTicks) {
      return await window.__RTS__.stepTicks(n);
    }
    return window.__RTS__?.getStatus?.()?.tick ?? 0;
  }, ticks);
  await session.waitFrames(3);
  if (result && ticks > 0 && after <= before) {
    addFinding(
      result,
      'P0',
      '@rust-sim',
      'SIM_TICK_FROZEN',
      `stepTicks(${ticks}) failed to advance simulation tick (stayed at tick ${before} -> ${after})`
    );
  }
  return after;
}

export async function resetMotionMetrics(session) {
  await session.page.evaluate(async () => {
    if (typeof window.__RTS__?.resetMotionMetrics === 'function') {
      await window.__RTS__.resetMotionMetrics();
    }
  });
}

export async function setPaused(session, paused) {
  await session.page.evaluate(async (p) => {
    if (window.__RTS__?.setPaused) {
      await window.__RTS__.setPaused(p);
    }
  }, paused);
  await session.waitFrames(2);
}

export async function projectWorld(page, x, y, z) {
  return page.evaluate(
    ({ x, y, z }) => {
      if (!window.__RTS__?.projectWorldToScreen) return null;
      return window.__RTS__.projectWorldToScreen(x, y, z);
    },
    { x, y, z }
  );
}

export async function screenToWorld(page, px, py) {
  return page.evaluate(
    ({ px, py }) => {
      if (!window.__RTS__?.screenToWorld) return null;
      return window.__RTS__.screenToWorld(px, py);
    },
    { px, py }
  );
}

export async function getSelectedSummary(page) {
  return page.evaluate(() => {
    if (window.__RTS__?.getSelectedSummary) {
      return window.__RTS__.getSelectedSummary();
    }
    return null;
  });
}

export async function realClickScreen(session, x, y, button = 'left') {
  await session.page.mouse.move(x, y);
  await session.page.mouse.click(x, y, { button });
  await session.waitFrames(2);
}

export async function realDragBox(session, x0, y0, x1, y1, button = 'left') {
  await session.page.mouse.move(x0, y0);
  await session.page.mouse.down({ button });
  const steps = 8;
  for (let i = 1; i <= steps; i++) {
    const t = i / steps;
    await session.page.mouse.move(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
  }
  await session.page.mouse.up({ button });
  await session.waitFrames(3);
}

export async function testScrollZoomCursorDrift(session, screenX, screenY, deltaY = -360) {
  const before = await screenToWorld(session.page, screenX, screenY);
  if (!before) return { tested: false, reason: 'screenToWorld unavailable' };

  await session.page.mouse.move(screenX, screenY);
  await session.page.mouse.wheel(0, deltaY);
  // Let smooth camera interpolation settle
  await session.waitFrames(25);

  const after = await screenToWorld(session.page, screenX, screenY);
  if (!after) return { tested: false, reason: 'screenToWorld after failed' };

  const drift = Math.hypot(after.x - before.x, after.z - before.z);
  return {
    tested: true,
    before,
    after,
    driftTiles: Number(drift.toFixed(3)),
  };
}

export async function auditHudLayout(session, label, result) {
  const audit = await session.page.evaluate(() => {
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const nativeAudit =
      typeof window.__RTS__?.getHudLayoutAudit === 'function'
        ? window.__RTS__.getHudLayoutAudit()
        : null;

    const isVisible = (el) => {
      const style = window.getComputedStyle(el);
      if (style.display === 'none' || style.visibility === 'hidden' || Number(style.opacity) === 0) {
        return false;
      }
      const r = el.getBoundingClientRect();
      return r.width > 1 && r.height > 1;
    };

    const panels = Array.from(document.querySelectorAll('.hud-panel')).filter(isVisible);
    const panelRects = panels.map((el) => {
      const r = el.getBoundingClientRect();
      return {
        className: el.className,
        left: Math.round(r.left),
        top: Math.round(r.top),
        right: Math.round(r.right),
        bottom: Math.round(r.bottom),
        width: Math.round(r.width),
        height: Math.round(r.height),
      };
    });

    const overlaps = [];
    for (let i = 0; i < panelRects.length; i++) {
      for (let j = i + 1; j < panelRects.length; j++) {
        const a = panelRects[i];
        const b = panelRects[j];
        const ox = Math.min(a.right, b.right) - Math.max(a.left, b.left);
        const oy = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top);
        if (ox > 2 && oy > 2) {
          overlaps.push({ a: a.className, b: b.className, ox, oy });
        }
      }
    }

    const clipped = [];
    const checkEls = Array.from(
      document.querySelectorAll('.hud-panel, .hud-panel button, .hud-panel .badge')
    ).filter(isVisible);
    for (const el of checkEls) {
      const r = el.getBoundingClientRect();
      if (r.left < -1 || r.top < -1 || r.right > vw + 1 || r.bottom > vh + 1) {
        clipped.push({
          tag: el.tagName,
          id: el.id || el.className,
          text: (el.textContent || '').trim().slice(0, 32),
          rect: {
            left: Math.round(r.left),
            top: Math.round(r.top),
            right: Math.round(r.right),
            bottom: Math.round(r.bottom),
          },
        });
      }
    }

    const textOverflows = [];
    const btnEls = Array.from(document.querySelectorAll('.hud-panel button, .hud-panel .badge')).filter(
      isVisible
    );
    for (const el of btnEls) {
      if (el.scrollWidth > el.clientWidth + 3) {
        textOverflows.push({
          id: el.id || el.className,
          text: (el.textContent || '').trim().slice(0, 32),
          scrollWidth: el.scrollWidth,
          clientWidth: el.clientWidth,
        });
      }
    }

    // Check top toolbar multi-row wrap
    let toolbarWrappedRows = 1;
    const toolbar = document.querySelector('.hud-team-tools');
    if (toolbar && isVisible(toolbar)) {
      const btns = Array.from(toolbar.querySelectorAll('button, select')).filter(isVisible);
      const rowTops = [];
      for (const b of btns) {
        const top = Math.round(b.getBoundingClientRect().top);
        if (!rowTops.some((t) => Math.abs(t - top) <= 6)) {
          rowTops.push(top);
        }
      }
      toolbarWrappedRows = rowTops.length;
    }

    // Check top bar total height (telemetry / economy wrapping badly)
    const topPanels = Array.from(document.querySelectorAll('.hud-top > .hud-panel')).filter(isVisible);
    const maxTopPanelHeight = topPanels.reduce(
      (acc, el) => Math.max(acc, Math.round(el.getBoundingClientRect().height)),
      0
    );

    // Check selection card header title vs subtitle collision (gap < 4px)
    const headerCollisions = [];
    const selHeader = document.querySelector('.hud-selection .panel-header, .hud-selection .selection-header, #hud-sel-title')?.parentElement;
    if (selHeader && isVisible(selHeader)) {
      const kids = Array.from(selHeader.children).filter(isVisible);
      for (let i = 0; i < kids.length - 1; i++) {
        const ra = kids[i].getBoundingClientRect();
        const rb = kids[i + 1].getBoundingClientRect();
        if (Math.abs(ra.top - rb.top) < 12) {
          const gap = rb.left - ra.right;
          if (gap < 4) {
            headerCollisions.push({
              leftText: (kids[i].textContent || '').trim(),
              rightText: (kids[i + 1].textContent || '').trim(),
              gapPx: Math.round(gap),
            });
          }
        }
      }
    }

    // Check toolbar buttons for emoji/dingbat chars that render as tofu boxes on Linux Chromium
    const tofuRiskButtons = [];
    const tofuRe = /[\u2600-\u27BF\u{1F300}-\u{1FAFF}]/u;
    if (toolbar && isVisible(toolbar)) {
      const btns = Array.from(toolbar.querySelectorAll('button')).filter(isVisible);
      for (const b of btns) {
        const txt = (b.textContent || '').trim();
        if (tofuRe.test(txt)) {
          tofuRiskButtons.push(txt);
        }
      }
    }

    return {
      viewport: { vw, vh },
      panelCount: panelRects.length,
      overlaps,
      clipped,
      textOverflows,
      toolbarWrappedRows,
      maxTopPanelHeight,
      headerCollisions,
      tofuRiskButtons,
      nativeAudit,
    };
  });

  if (audit.overlaps.length > 0) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'HUD_PANEL_OVERLAP',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Overlapping HUD panels: ${JSON.stringify(audit.overlaps)}`
    );
  }
  if (audit.clipped.length > 0) {
    addFinding(
      result,
      'P0',
      '@web-frontend',
      'HUD_OFFSCREEN_CLIP',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Clipped off-screen HUD elements (${audit.clipped.length}): ${JSON.stringify(audit.clipped.slice(0, 3))}`
    );
  }
  if (audit.textOverflows.length > 0) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'HUD_TEXT_OVERFLOW',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Overflowing HUD button/badge text: ${JSON.stringify(audit.textOverflows.slice(0, 3))}`
    );
  }
  if (audit.toolbarWrappedRows > 1) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'HUD_TOOLBAR_WRAP',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Top-center toolbar wrapped onto ${audit.toolbarWrappedRows} rows`
    );
  }
  if (audit.maxTopPanelHeight > 78) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'HUD_TOPBAR_TALL_WRAP',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Top HUD panel height ${audit.maxTopPanelHeight}px (>78px, indicates awkward text/badge wrapping)`
    );
  }
  if (audit.headerCollisions.length > 0) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'HUD_HEADER_COLLISION',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Selection header title/subtitle touch or overlap: ${JSON.stringify(audit.headerCollisions)}`
    );
  }
  if (audit.tofuRiskButtons.length > 0) {
    addFinding(
      result,
      'P1',
      '@web-frontend',
      'HUD_TOFU_GLYPHS',
      `[${label} ${audit.viewport.vw}x${audit.viewport.vh}] Toolbar buttons use emoji/dingbat chars that render as missing-glyph boxes on Linux: ${JSON.stringify(audit.tofuRiskButtons)}`
    );
  }

  return audit;
}
