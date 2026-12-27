<script lang="ts">
import { tick } from "svelte";
import Icon from "@iconify/svelte";
import { portal } from "#lib/helper/portal";
import { player } from "#lib/stores/player/player.store";
import { listenedHistory, type ListenedEntry } from "#lib/stores/player/listenedHistory.store";
import { handlePlayTrack } from "#lib/actions/player/PlayerAction";
import { queueState, orderMode } from "#lib/stores/queue/queueState.store";
import { toasts } from "#lib/stores/ui/toast.store";
import {
  loadIndexedFolderGroups,
  loadPlayCountsMap,
  orderModeLabel,
  type IndexedFolderGroup,
} from "#lib/helper/queue/queueOrderHelper";
import {
  nowPlayingOpened,
  nowPlayingTab,
  closeNowPlaying,
  setNowPlayingTab,
} from "#lib/stores/player/nowPlayingOverlay.store";
import { playerService } from "#lib/services/player/player.service";
import { getLyrics, refreshLyrics, type Lyrics } from "#lib/services/lyrics/lyrics.service";
import {
  parseLrc,
  findActiveLineIndex,
  computeEnhancedWordProgress,
  findActiveWordIndex,
  type LrcLine,
  type LrcWord,
} from "#lib/helper/lyrics/lrcParser";
import { hasNonLatinIndic, romanizeLine } from "#lib/helper/lyrics/transliterate";
import { readLocal, writeLocal } from "#lib/helper/tools/storage";
import { resolveCoverSrc } from "#lib/helper/tools/coverHelper";
import { displayTitle } from "#lib/helper/tools/stringTools";
import { minutesSeconds, formatTime } from "#lib/helper/tools/dateTools";
import { dsdLabel, formatBitrate, formatDsdRate, isDsdFormat } from "#lib/helper/tools/audioFormatTools";
import { playbackPipelineStore, pipelineMode } from "#lib/stores/player/playbackPipeline.store";
import { audioDevicesStore } from "#lib/stores/audio/audioDevices.store";
import { describeOutput } from "#lib/helper/audio/deviceLabel";
import { CHAINE } from "#lib/helper/audio/audioChain";
import { detectOS } from "#lib/helper/tools/osDetection";
import { settingsStore } from "#lib/stores/settings/settings.store";
import { networkPlayerStore } from "#lib/stores/audio/networkPlayer.store";
import { volume, applyVolume, flushVolume } from "#lib/stores/player/volume.store";
import { volumeWheel } from "#lib/helper/player/smoothVolumeWheel";
import { liked } from "#lib/stores/playlist/like.store";
import { chapters } from "#lib/stores/podcast/chapters.store";
import { t, currentLocale } from "#lib/i18n";
import { perfMode } from "#lib/stores/ui/perfMode.store";
import { isDocumentHidden } from "#lib/stores/ui/visibility.store";
import BlurredCover from "#lib/components/ui/image/BlurredCover.svelte";
import CoverImg from "#lib/components/ui/image/CoverImg.svelte";
import PlayerProgressBar from "#lib/components/player/PlayerProgressBar.svelte";
import LoadingRing from "#lib/components/ui/loader/LoadingRing.svelte";

const SOURCES: Record<string, string> = {
  sidecar: "mini.src_sidecar",
  lrclib: "mini.src_lrclib",
  manual: "mini.src_manual",
  server: "mini.src_server",
};

type LyricsStatus = "idle" | "loading" | "ready" | "empty" | "error";

// Mount/visibility state separated so scale+fade entrance & exit never snap.
let panelRendered = $state(false);
let openTransition = $state(false);
let closeTimer: ReturnType<typeof setTimeout> | undefined;
let rafId = 0;

$effect(() => {
  if ($nowPlayingOpened) {
    clearTimeout(closeTimer);
    panelRendered = true;
    cancelAnimationFrame(rafId);
    if ($perfMode === "low-power") {
      openTransition = true;
      return;
    }
    rafId = requestAnimationFrame(() => {
      rafId = requestAnimationFrame(() => {
        openTransition = true;
      });
    });
  } else {
    openTransition = false;
    clearTimeout(closeTimer);
    cancelAnimationFrame(rafId);
    if ($perfMode === "low-power") {
      panelRendered = false;
      return;
    }
    closeTimer = setTimeout(() => {
      panelRendered = false;
    }, 290);
  }
  return () => {
    clearTimeout(closeTimer);
    cancelAnimationFrame(rafId);
  };
});

function handleKeydown(e: KeyboardEvent) {
  if (e.key === "Escape" && $nowPlayingOpened) {
    closeNowPlaying();
  }
}

// ─── Active track & playback metadata ───
const queueTrackList = $derived($queueState.tracks);
const currentIndex = $derived($queueState.currentIndex);
const currentQueueTrack = $derived(currentIndex >= 0 ? queueTrackList[currentIndex] ?? null : null);

const upcomingTracks = $derived(
  currentIndex >= 0
    ? queueTrackList.slice(currentIndex + 1).map((track, offset) => ({
        track,
        realIndex: currentIndex + 1 + offset,
        upNextNumber: offset + 1,
      }))
    : queueTrackList.map((track, offset) => ({
        track,
        realIndex: offset,
        upNextNumber: offset + 1,
      })),
);

// Listened-only history (excludes early-skipped tracks without altering queueState / |< button)
const previousTracks = $derived($listenedHistory);

function handlePlayHistoryEntry(entry: ListenedEntry) {
  const idx = queueTrackList.findIndex((t) => t.path === entry.path);
  if (idx >= 0) {
    if (idx === currentIndex) {
      listenedHistory.onReplaySameTrack(entry.path);
      playerService.playFile(queueTrackList[idx]);
    } else {
      queueState.setCurrentIndex(idx);
    }
    return;
  }
  void handlePlayTrack(entry.path);
}

// Collapsed-by-default session History toggle inside Queue panel
let historyExpanded = $state(false);

// ─── Library Folder Picker in Queue Header (zero OS dialog lag) ───
let folderMenuOpen = $state(false);
let folderLoading = $state(false);
let folderGroups = $state<IndexedFolderGroup[]>([]);
let folderWrapEl = $state<HTMLDivElement | null>(null);

async function toggleFolderMenu() {
  folderMenuOpen = !folderMenuOpen;
  if (!folderMenuOpen) return;
  folderLoading = true;
  try {
    folderGroups = await loadIndexedFolderGroups(pathFile);
  } finally {
    folderLoading = false;
  }
}

async function handleReplaceWithFolder(group: IndexedFolderGroup) {
  const count = await queueState.replaceUpcoming(group.tracks);
  folderMenuOpen = false;
  toasts.push({
    type: count > 0 ? "success" : "info",
    title: count > 0 ? `Queued ${count} ${count === 1 ? "track" : "tracks"} from "${group.name}"` : "No new tracks to add",
    duration: 2400,
  });
}

async function handleAppendFolder(group: IndexedFolderGroup) {
  const count = await queueState.appendUpcoming(group.tracks);
  folderMenuOpen = false;
  toasts.push({
    type: count > 0 ? "success" : "info",
    title: count > 0 ? `Added ${count} ${count === 1 ? "track" : "tracks"} from "${group.name}"` : "No new tracks to add",
    duration: 2400,
  });
}

async function handleCycleOrderMode() {
  const current = $orderMode;
  const playCounts = current === "shuffle" ? await loadPlayCountsMap() : undefined;
  const next = await queueState.cycleOrderMode(playCounts);
  toasts.push({
    type: "info",
    title: orderModeLabel(next),
    duration: 1800,
  });
}

$effect(() => {
  if (!folderMenuOpen) return;
  const onDocClick = (e: MouseEvent) => {
    const target = e.target as Node | null;
    if (folderWrapEl && target && !folderWrapEl.contains(target)) {
      folderMenuOpen = false;
    }
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.stopPropagation();
      folderMenuOpen = false;
    }
  };
  const timer = setTimeout(() => {
    document.addEventListener("click", onDocClick);
  }, 20);
  document.addEventListener("keydown", onKeyDown, true);
  return () => {
    clearTimeout(timer);
    document.removeEventListener("click", onDocClick);
    document.removeEventListener("keydown", onKeyDown, true);
  };
});

// ─── Physical Pointer-Event Queue Reordering & FLIP Step Swaps ───
// GPU-only transforms, fixed floating preview card via portal (zero overflow clipping),
// live parting neighbors measured from untransformed offsetTop (zero oscillation),
// temporary content-visibility opt-out during drag/FLIP, zero idle rAF loops.
type QueueTrackItem = (typeof upcomingTracks)[number]["track"];
type DragGhostData = {
  track: QueueTrackItem;
  upNextNumber: number;
  left: number;
  top: number;
  width: number;
  height: number;
};

let queueScrollEl = $state<HTMLDivElement | null>(null);
let queueListEl = $state<HTMLDivElement | null>(null);
let dragFromRealIndex = $state<number | null>(null);
let dragTargetRealIndex = $state<number | null>(null);
let dragRowStep = $state<number>(60);
let isQueueDragging = $state(false);
let isQueueFlipping = $state(false);
let dragGhost = $state<DragGhostData | null>(null);
let dragGhostEl = $state<HTMLDivElement | null>(null);
let settledQueueId = $state<string | null>(null);
let settleFlashTimer: ReturnType<typeof setTimeout> | undefined;
let settleCommitTimer: ReturnType<typeof setTimeout> | undefined;
let flipCleanupTimer: ReturnType<typeof setTimeout> | undefined;
let activeFlipAnims: Animation[] = [];
let activeFlipRows: HTMLElement[] = [];
let flipGeneration = 0;
let dragAutoScrollRaf = 0;
let dragFrameRaf = 0;
let dragSettleRunning = false;

let dragClientX = 0;
let dragClientY = 0;
let dragStartX = 0;
let dragStartY = 0;
let dragPointerOffsetY = 0;
let dragGhostStartTop = 0;
let dragGhostHeight = 56;
let dragVelPrevY = 0;
let dragVelPrevTime = 0;
let dragTiltDeg = 0;
let dragSlotTops: Map<number, number> = new Map();
let dragMinRealIndex = 0;
let dragMaxRealIndex = 0;

function stopDragRafs() {
  if (dragAutoScrollRaf) {
    cancelAnimationFrame(dragAutoScrollRaf);
    dragAutoScrollRaf = 0;
  }
  if (dragFrameRaf) {
    cancelAnimationFrame(dragFrameRaf);
    dragFrameRaf = 0;
  }
}

function triggerSettleFlash(queueId: string) {
  if ($perfMode === "low-power") return;
  clearTimeout(settleFlashTimer);
  settledQueueId = queueId;
  settleFlashTimer = setTimeout(() => {
    if (settledQueueId === queueId) settledQueueId = null;
  }, 300);
}

function getRowShiftPx(realIndex: number): number {
  if (dragFromRealIndex === null || dragTargetRealIndex === null) return 0;
  const from = dragFromRealIndex;
  const to = dragTargetRealIndex;
  if (from === to) return 0;
  if (realIndex === from) {
    // Move the recessed dashed hole cleanly to the live target slot
    return (to - from) * dragRowStep;
  }
  if (to > from && realIndex > from && realIndex <= to) {
    return -dragRowStep;
  }
  if (to < from && realIndex >= to && realIndex < from) {
    return dragRowStep;
  }
  return 0;
}

function measureSlotTops() {
  dragSlotTops = new Map();
  if (!queueListEl) return;
  const rows = queueListEl.querySelectorAll<HTMLElement>("[data-queue-real-index]");
  const sorted: { idx: number; top: number; height: number }[] = [];
  for (const row of rows) {
    const idx = Number(row.dataset.queueRealIndex);
    if (!Number.isFinite(idx)) continue;
    dragSlotTops.set(idx, row.offsetTop);
    sorted.push({ idx, top: row.offsetTop, height: row.offsetHeight });
  }
  sorted.sort((a, b) => a.idx - b.idx);
  if (sorted.length >= 2) {
    dragRowStep = Math.max(40, sorted[1].top - sorted[0].top);
    dragMinRealIndex = sorted[0].idx;
    dragMaxRealIndex = sorted[sorted.length - 1].idx;
  } else if (sorted.length === 1) {
    dragRowStep = Math.max(40, sorted[0].height + 4);
    dragMinRealIndex = sorted[0].idx;
    dragMaxRealIndex = sorted[0].idx;
  }
}

function computeTargetIndexFromGhost() {
  if (!queueListEl || dragFromRealIndex === null || dragSlotTops.size === 0) return;
  const listViewportTop = queueListEl.getBoundingClientRect().top;
  const ghostTop = dragClientY - dragPointerOffsetY;
  const ghostCenterY = ghostTop + dragGhostHeight / 2;

  let bestIdx = dragFromRealIndex;
  let bestDist = Infinity;
  for (const [idx, offsetTop] of dragSlotTops.entries()) {
    const slotCenterY = listViewportTop + offsetTop + dragGhostHeight / 2;
    const d = Math.abs(ghostCenterY - slotCenterY);
    if (d < bestDist) {
      bestDist = d;
      bestIdx = idx;
    }
  }
  bestIdx = Math.max(dragMinRealIndex, Math.min(dragMaxRealIndex, bestIdx));
  if (bestIdx !== dragTargetRealIndex) {
    dragTargetRealIndex = bestIdx;
  }
}

function renderGhostTransform(isLowPower: boolean) {
  dragFrameRaf = 0;
  if (!dragGhostEl || !isQueueDragging || dragSettleRunning) return;
  const dy = dragClientY - dragPointerOffsetY - dragGhostStartTop;
  const dx = isLowPower ? 0 : Math.max(-6, Math.min(6, (dragClientX - dragStartX) * 0.1));
  if (isLowPower) {
    dragGhostEl.style.transform = `translate3d(0px, ${dy.toFixed(1)}px, 0)`;
    return;
  }
  const now = performance.now();
  const dt = Math.max(8, now - dragVelPrevTime);
  const vy = (dragClientY - dragVelPrevY) / dt; // px/ms
  dragVelPrevY = dragClientY;
  dragVelPrevTime = now;
  const targetTilt = Math.max(-1, Math.min(1, vy * 0.65));
  dragTiltDeg += (targetTilt - dragTiltDeg) * 0.45;
  if (Math.abs(dragTiltDeg) < 0.02) dragTiltDeg = 0;
  dragGhostEl.style.transform = `translate3d(${dx.toFixed(1)}px, ${dy.toFixed(1)}px, 0) scale(1.025) rotate(${dragTiltDeg.toFixed(2)}deg)`;
}

function stepDragAutoScroll() {
  dragAutoScrollRaf = 0;
  if (!queueScrollEl || !isQueueDragging || dragSettleRunning) return;
  const rect = queueScrollEl.getBoundingClientRect();
  const edge = 46;
  let delta = 0;
  if (dragClientY < rect.top + edge && queueScrollEl.scrollTop > 0) {
    delta = -Math.ceil(((rect.top + edge - dragClientY) / edge) * 10);
  } else if (
    dragClientY > rect.bottom - edge &&
    queueScrollEl.scrollTop + queueScrollEl.clientHeight < queueScrollEl.scrollHeight - 1
  ) {
    delta = Math.ceil(((dragClientY - (rect.bottom - edge)) / edge) * 10);
  }
  if (delta !== 0) {
    queueScrollEl.scrollTop += delta;
    computeTargetIndexFromGhost();
    renderGhostTransform($perfMode === "low-power");
    dragAutoScrollRaf = requestAnimationFrame(stepDragAutoScroll);
  }
}

function clearGlobalDragState() {
  if (typeof document !== "undefined") {
    document.body.classList.remove("sonora-queue-grabbing");
  }
}

function resetDragStateImmediately() {
  stopDragRafs();
  clearTimeout(settleCommitTimer);
  clearGlobalDragState();
  isQueueDragging = false;
  dragSettleRunning = false;
  dragFromRealIndex = null;
  dragTargetRealIndex = null;
  dragGhost = null;
  dragTiltDeg = 0;
}

function handleQueuePointerDown(
  e: PointerEvent,
  realIndex: number,
  track: QueueTrackItem,
  upNextNumber: number,
) {
  if (e.button !== 0 || upcomingTracks.length < 2 || dragSettleRunning) return;
  e.preventDefault();
  e.stopPropagation();

  const handleEl = e.currentTarget as HTMLElement;
  const rowEl = handleEl.closest("[data-queue-real-index]") as HTMLElement | null;
  if (!rowEl || !queueListEl) return;

  const pointerId = e.pointerId;
  const startX = e.clientX;
  const startY = e.clientY;
  dragClientX = startX;
  dragClientY = startY;
  dragStartX = startX;
  dragStartY = startY;

  let active = false;
  try {
    handleEl.setPointerCapture(pointerId);
  } catch {
    // Capture unavailable on synthetic pointer events
  }

  const cleanupListeners = () => {
    window.removeEventListener("pointermove", onMove);
    window.removeEventListener("pointerup", onUp);
    window.removeEventListener("pointercancel", onCancel);
    window.removeEventListener("keydown", onDragKeyDown, true);
    try {
      if (handleEl.hasPointerCapture(pointerId)) handleEl.releasePointerCapture(pointerId);
    } catch {
      // Ignore release errors
    }
  };

  const activateDrag = () => {
    if (active) return;
    active = true;
    const rect = rowEl.getBoundingClientRect();
    dragPointerOffsetY = startY - rect.top;
    dragGhostStartTop = rect.top;
    dragGhostHeight = rect.height;
    dragVelPrevY = dragClientY;
    dragVelPrevTime = performance.now();
    dragTiltDeg = 0;

    isQueueDragging = true;
    dragFromRealIndex = realIndex;
    dragTargetRealIndex = realIndex;
    dragGhost = {
      track,
      upNextNumber,
      left: rect.left,
      top: rect.top,
      width: rect.width,
      height: rect.height,
    };
    document.body.classList.add("sonora-queue-grabbing");
    // Measure untransformed slot offsets after disabling content-visibility: auto
    void tick().then(() => {
      measureSlotTops();
      computeTargetIndexFromGhost();
      renderGhostTransform($perfMode === "low-power");
    });
  };

  const finishDrag = (commit: boolean) => {
    cleanupListeners();
    stopDragRafs();
    clearGlobalDragState();

    if (!active) return;

    const from = dragFromRealIndex;
    const to = dragTargetRealIndex;
    const isLowPower = $perfMode === "low-power";
    const movedTrackId = track.queueId;

    if (from === null || to === null) {
      resetDragStateImmediately();
      return;
    }

    const landingIndex = commit ? to : from;
    const listTop = queueListEl ? queueListEl.getBoundingClientRect().top : 0;
    const landingOffset = dragSlotTops.get(landingIndex);
    const landingTop = landingOffset !== undefined ? listTop + landingOffset : dragGhostStartTop;
    const dy = landingTop - dragGhostStartTop;

    // On cancel, clear displaced rows so they glide back smoothly to rest
    if (!commit) {
      dragTargetRealIndex = from;
    }

    // Smooth landing glide to target slot before committing DOM reorder (zero jump/flicker).
    // Low Power keeps the lightweight GPU-only translate3d glide (without scale/tilt/shadow/flash).
    if (!dragGhostEl) {
      resetDragStateImmediately();
      if (commit && to !== from) {
        void queueState.reorderTracks(from, to);
      }
      return;
    }

    dragSettleRunning = true;
    dragGhostEl.style.transition = "transform 150ms cubic-bezier(0.2, 0, 0, 1)";
    dragGhostEl.style.transform = isLowPower
      ? `translate3d(0px, ${dy.toFixed(1)}px, 0)`
      : `translate3d(0px, ${dy.toFixed(1)}px, 0) scale(1) rotate(0deg)`;

    clearTimeout(settleCommitTimer);
    settleCommitTimer = setTimeout(() => {
      if (commit && to !== from) {
        void queueState.reorderTracks(from, to);
        resetDragStateImmediately();
        triggerSettleFlash(movedTrackId);
      } else {
        resetDragStateImmediately();
      }
    }, 155);
  };

  const onMove = (ev: PointerEvent) => {
    if (ev.pointerId !== pointerId) return;
    dragClientX = ev.clientX;
    dragClientY = ev.clientY;
    if (!active) {
      if (Math.hypot(ev.clientX - startX, ev.clientY - startY) < 4) return;
      activateDrag();
      return;
    }
    computeTargetIndexFromGhost();
    if (!dragFrameRaf) {
      dragFrameRaf = requestAnimationFrame(() => renderGhostTransform($perfMode === "low-power"));
    }
    if (!dragAutoScrollRaf) {
      dragAutoScrollRaf = requestAnimationFrame(stepDragAutoScroll);
    }
  };

  const onUp = (ev: PointerEvent) => {
    if (ev.pointerId !== pointerId) return;
    finishDrag(true);
  };

  const onCancel = (ev: PointerEvent) => {
    if (ev.pointerId !== pointerId) return;
    finishDrag(false);
  };

  const onDragKeyDown = (ev: KeyboardEvent) => {
    if (ev.key === "Escape" && active) {
      ev.preventDefault();
      ev.stopPropagation();
      finishDrag(false);
    }
  };

  window.addEventListener("pointermove", onMove, { passive: true });
  window.addEventListener("pointerup", onUp);
  window.addEventListener("pointercancel", onCancel);
  window.addEventListener("keydown", onDragKeyDown, true);
}

function cancelActiveFlip() {
  clearTimeout(flipCleanupTimer);
  for (const anim of activeFlipAnims) {
    try {
      anim.cancel();
    } catch {
      // Already finished/cancelled
    }
  }
  activeFlipAnims = [];
  for (const row of activeFlipRows) {
    row.classList.remove("sonora-queue-flip-moved", "sonora-queue-flip-neighbor");
    row.style.zIndex = "";
  }
  activeFlipRows = [];
}

// Cleanup drag/FLIP timers/classes if Now Playing closes mid-interaction
$effect(() => {
  if (!panelRendered) {
    resetDragStateImmediately();
    cancelActiveFlip();
    clearTimeout(settleFlashTimer);
    isQueueFlipping = false;
  }
});

async function moveQueueItem(realIndex: number, delta: -1 | 1) {
  if (isQueueDragging || dragSettleRunning) return;
  const minIdx = currentIndex >= 0 ? currentIndex + 1 : 0;
  const maxIdx = queueTrackList.length - 1;
  const to = realIndex + delta;
  if (to < minIdx || to > maxIdx) return;

  const movedTrack = queueTrackList[realIndex];
  if (!movedTrack) return;

  if (!queueListEl) {
    await queueState.reorderTracks(realIndex, to);
    return;
  }

  // Cancel any in-flight WAAPI swap cleanly so rapid ↑/↓ taps never lock or flicker
  const gen = ++flipGeneration;
  cancelActiveFlip();

  // Disable content-visibility: auto BEFORE measuring untransformed first positions
  isQueueFlipping = true;
  await tick();
  if (gen !== flipGeneration || !queueListEl) return;

  const firstTops = new Map<string, number>();
  const beforeRows = queueListEl.querySelectorAll<HTMLElement>("[data-queue-id]");
  for (const row of beforeRows) {
    const id = row.dataset.queueId;
    if (id) firstTops.set(id, row.offsetTop);
  }

  // Optimistic store update is synchronous — tick immediately (never waits on SQLite I/O)
  void queueState.reorderTracks(realIndex, to);
  await tick();
  if (gen !== flipGeneration || !queueListEl) return;

  const newAnims: Animation[] = [];
  const newRows: HTMLElement[] = [];
  const afterRows = queueListEl.querySelectorAll<HTMLElement>("[data-queue-id]");
  for (const row of afterRows) {
    const id = row.dataset.queueId;
    if (!id) continue;
    const firstTop = firstTops.get(id);
    if (firstTop === undefined) continue;
    const dy = firstTop - row.offsetTop;
    if (Math.abs(dy) <= 0.5) continue;

    const isMoved = id === movedTrack.queueId;
    row.classList.add(isMoved ? "sonora-queue-flip-moved" : "sonora-queue-flip-neighbor");
    row.style.zIndex = isMoved ? "2" : "1";
    newRows.push(row);

    if (typeof row.animate === "function") {
      const anim = row.animate(
        [
          { transform: `translate3d(0, ${dy.toFixed(1)}px, 0)` },
          { transform: "translate3d(0, 0, 0)" },
        ],
        {
          duration: 240,
          easing: "cubic-bezier(0.22, 1, 0.36, 1)",
        },
      );
      newAnims.push(anim);
    }
  }

  activeFlipAnims = newAnims;
  activeFlipRows = newRows;

  // Brief Champagne settle confirmation flash in Standard mode (auto-skipped in Low Power)
  triggerSettleFlash(movedTrack.queueId);

  const finishFlip = () => {
    if (gen !== flipGeneration) return;
    cancelActiveFlip();
    isQueueFlipping = false;
  };

  if (newAnims.length === 0) {
    finishFlip();
    return;
  }

  let remaining = newAnims.length;
  for (const anim of newAnims) {
    anim.onfinish = () => {
      remaining -= 1;
      if (remaining <= 0) finishFlip();
    };
  }
  // Safety fallback if an animation is cancelled/paused by a hidden tab
  flipCleanupTimer = setTimeout(finishFlip, 300);
}

// ─── Secondary compact controls (volume mute + slider, -10s/+10s, stop) ───
let lastNonZeroVolume = 80;
$effect(() => {
  if ($volume > 0) lastNonZeroVolume = $volume;
});

function toggleMuteVolume() {
  if ($volume > 0) applyVolume(0, { immediate: true });
  else applyVolume(lastNonZeroVolume > 0 ? lastNonZeroVolume : 80, { immediate: true });
}

// Pause auto-centering lyric scroll briefly after manual user scroll
let userScrollingLyricsUntil = 0;
function pauseLyricAutoScroll() {
  userScrollingLyricsUntil = Date.now() + 3000;
}

const audioFile = $derived($player?.audioFile);
const audioTags = $derived(audioFile?.tags);
const pathFile = $derived($player?.pathFile ?? currentQueueTrack?.path ?? null);
const hasTrack = $derived(!!(pathFile || currentQueueTrack));
const isPlaying = $derived($player?.status === "playing");
const enAttente = $derived(isPlaying && !!$player?.isPreparing);
const rawDuration = $derived($player?.duration || currentQueueTrack?.duration || 0);
const duration = $derived(Number.isFinite(rawDuration) && rawDuration > 0 ? rawDuration : 0);
const rawJsPosition = $derived($player?.jsPosition ?? 0);
const jsPosition = $derived(Number.isFinite(rawJsPosition) && rawJsPosition >= 0 ? rawJsPosition : 0);
const jsPositionPercent = $derived(duration > 0 ? Math.min(100, Math.max(0, (jsPosition / duration) * 100)) : 0);
const episode = $derived(audioTags?.media_type === "podcast");
const listeChapitres = $derived(episode ? $chapters.list : []);

const trackTitle = $derived(
  currentQueueTrack?.title
    ? currentQueueTrack.title
    : displayTitle(audioTags?.title, pathFile, $t("common.unknown_title")),
);
const trackArtist = $derived(
  audioTags?.artist ?? currentQueueTrack?.artist ?? $t("common.unknown_artist"),
);
const trackAlbum = $derived(audioTags?.album ?? "");
const trackYear = $derived(audioTags?.year ?? "");

const nombre = $derived(new Intl.NumberFormat($currentLocale, { maximumFractionDigits: 1 }));
const khz = (hz: number) => `${nombre.format(hz / 1000)} kHz`;
const formatBadge = $derived(
  !audioFile
    ? null
    : isDsdFormat(audioFile.audio_format)
      ? dsdLabel(audioFile.sample_rate)
      : audioFile.audio_format?.toUpperCase() ?? null,
);
const specSummary = $derived.by(() => {
  if (!audioFile) return null;
  const parts: string[] = [];
  if (formatBadge) parts.push(formatBadge);
  if (audioFile.bits_per_sample && !isDsdFormat(audioFile.audio_format)) {
    parts.push(`${audioFile.bits_per_sample}-bit`);
  }
  if (audioFile.sample_rate) {
    parts.push(isDsdFormat(audioFile.audio_format) ? formatDsdRate(audioFile.sample_rate) : khz(audioFile.sample_rate));
  }
  return parts.join(" · ");
});

const debitTaille = $derived(
  [
    audioFile?.bitrate ? formatBitrate(audioFile.bitrate) : null,
    audioFile?.file_size
      ? $t("player.size_mb").replace("{n}", String(Math.round(audioFile.file_size / 1024 / 1024)))
      : null,
  ]
    .filter(Boolean)
    .join(" · "),
);

const surWindows = detectOS() === "windows";
const wasapiConfigured = $derived($settingsStore.wasapi_exclusive === "true");
const modeChaine = $derived(pipelineMode($playbackPipelineStore, $volume));
const chaine = $derived(modeChaine ? CHAINE[modeChaine] : null);
const nomSortie = $derived.by(() => {
  const brut = $playbackPipelineStore?.device_name;
  const d = $audioDevicesStore.devices.find((x) =>
    brut ? x.name === brut || x.displayName === brut : x.displayName === $audioDevicesStore.activeDisplayName,
  );
  return d ? describeOutput(d).nom : brut ? describeOutput({ name: brut }).nom : null;
});

const repetitions = ["off", "one", "all"] as const;
const libelleRepetition = $derived(
  $queueState.repeatMode === "one"
    ? $t("player.repeat_one")
    : $queueState.repeatMode === "all"
      ? $t("player.repeat_all")
      : $t("player.repeat_off"),
);

// ─── Artwork resolution (high-res full cover + static blurred ambient backdrop) ───
const embeddedCover = $derived(audioTags?.attached_images?.[0]?.image_src ?? null);
const sharpCoverPath = $derived(
  currentQueueTrack?.cover && currentQueueTrack.cover !== "/images/no-cd.png"
    ? currentQueueTrack.cover
    : embeddedCover ?? "/images/no-cd.png",
);

let bgCoverSrc = $state<string | null>(null);
let bgCoverChemin = $state<string | null>(null);

$effect(() => {
  const queueCover = currentQueueTrack?.cover;
  const embedded = embeddedCover;

  bgCoverChemin = null;

  if (queueCover && queueCover !== "/images/no-cd.png" && !queueCover.startsWith("data:") && !queueCover.startsWith("http") && !queueCover.startsWith("blob:")) {
    bgCoverChemin = queueCover;
    bgCoverSrc = null;
    return;
  }

  if (queueCover && (queueCover.startsWith("http") || queueCover.startsWith("data:"))) {
    bgCoverSrc = queueCover;
    return;
  }

  if (embedded && embedded !== "/images/no-cd.png") {
    if (embedded.startsWith("data:") || embedded.startsWith("http")) {
      bgCoverSrc = embedded;
    } else {
      let alive = true;
      resolveCoverSrc(embedded, "2x").then((url) => {
        if (alive) bgCoverSrc = url;
      });
      return () => {
        alive = false;
      };
    }
    return;
  }

  bgCoverSrc = null;
});

function handleSeek(percent: number) {
  if (duration) playerService.seekTo((percent / 100) * duration);
}

function handlePlayQueueIndex(index: number) {
  if (index === currentIndex) {
    playerService.handleTogglePlay();
    return;
  }
  queueState.setCurrentIndex(index);
}

// ─── Lyrics tab state ───
let lyricsStatus = $state<LyricsStatus>("idle");
let lyrics = $state<Lyrics | null>(null);
let lyricsError = $state<string | null>(null);
let isRefreshing = $state(false);
let syncedLines = $state<LrcLine[]>([]);
let lyricsScrollEl = $state<HTMLDivElement | null>(null);
let lineRefs: Record<number, HTMLElement> = {};
let lastScrolledIndex = -1;

const ROMANIZE_KEY = "sonora:romanize-lyrics";
const LYRICS_OFFSET_KEY = "sonora:lyrics-offset-ms";
const OFFSET_MIN = -2000;
const OFFSET_MAX = 2000;
const OFFSET_STEP = 25;

let romanizeEnabled = $state(
  typeof window !== "undefined" ? readLocal(ROMANIZE_KEY, "false") === "true" : false,
);

function toggleRomanize() {
  romanizeEnabled = !romanizeEnabled;
  writeLocal(ROMANIZE_KEY, String(romanizeEnabled));
}

function readSavedOffsetMs(): number {
  if (typeof window === "undefined") return 0;
  const n = Number(readLocal(LYRICS_OFFSET_KEY, "0"));
  if (!Number.isFinite(n)) return 0;
  return Math.max(OFFSET_MIN, Math.min(OFFSET_MAX, Math.round(n / OFFSET_STEP) * OFFSET_STEP));
}

let userLyricsOffsetMs = $state(readSavedOffsetMs());
let offsetMenuOpen = $state(false);
let offsetWrapEl = $state<HTMLDivElement | null>(null);

function setLyricsOffset(next: number) {
  const clamped = Math.max(OFFSET_MIN, Math.min(OFFSET_MAX, Math.round(next / OFFSET_STEP) * OFFSET_STEP));
  userLyricsOffsetMs = clamped;
  writeLocal(LYRICS_OFFSET_KEY, String(clamped));
}

function formatOffsetMs(ms: number): string {
  if (ms === 0) return "0ms";
  return ms > 0 ? `+${ms}ms` : `${ms}ms`;
}

$effect(() => {
  if (!offsetMenuOpen) return;
  const onDocClick = (e: MouseEvent) => {
    const target = e.target as Node | null;
    if (offsetWrapEl && target && !offsetWrapEl.contains(target)) {
      offsetMenuOpen = false;
    }
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      offsetMenuOpen = false;
    }
  };
  const timer = setTimeout(() => {
    document.addEventListener("click", onDocClick);
  }, 20);
  document.addEventListener("keydown", onKeyDown, true);
  return () => {
    clearTimeout(timer);
    document.removeEventListener("click", onDocClick);
    document.removeEventListener("keydown", onKeyDown, true);
  };
});

// Strict clock lock: zero positive anticipation.
// Positive userOffsetMs advances lyrics (earlier); negative delays lyrics (later, e.g. HDMI/TV audio).
const currentMs = $derived(Math.max(0, ($player?.jsPosition ?? 0) * 1000 + userLyricsOffsetMs));
const activeLineIndex = $derived(
  syncedLines.length > 0 ? findActiveLineIndex(syncedLines, currentMs) : -1,
);

const lyricsHasIndic = $derived.by(() => {
  if (syncedLines.length > 0) return syncedLines.some((l) => hasNonLatinIndic(l.text));
  return hasNonLatinIndic(lyrics?.plain);
});

const showRomanized = $derived(romanizeEnabled && lyricsHasIndic);

// Strict Apple Music sync: ONLY compute word-level timing when real Enhanced LRC
// word timestamps exist. Preserves 1:1 token length and startMs/endMs when romanized.
const lineWordsMap = $derived.by(() => {
  if (syncedLines.length === 0) return [] as (LrcWord[] | null)[];
  return syncedLines.map((line) => {
    if (!line.words || line.words.length === 0) return null;
    if (!showRomanized) return line.words;
    return line.words.map((w) => ({
      timeMs: w.timeMs,
      ...(w.endMs !== undefined ? { endMs: w.endMs } : {}),
      text: romanizeLine(w.text),
    }));
  });
});

const activeWordIndex = $derived(
  activeLineIndex >= 0 && lineWordsMap[activeLineIndex]
    ? findActiveWordIndex(lineWordsMap[activeLineIndex]!, currentMs)
    : -1,
);

// ─── Active-line-only rAF word sweep (zero repaints on inactive lines, stops when idle) ───
let lastJsSampleMs = 0;
let lastJsSampleAt = 0;
let wordSweepRaf = 0;

$effect(() => {
  const pos = $player?.jsPosition ?? 0;
  lastJsSampleMs = Number.isFinite(pos) && pos >= 0 ? pos * 1000 : 0;
  lastJsSampleAt = performance.now();
});

$effect(() => {
  const activeIdx = activeLineIndex;
  const words = activeIdx >= 0 ? lineWordsMap[activeIdx] : null;
  const activeEl = activeIdx >= 0 ? lineRefs[activeIdx] : null;
  const playing = isPlaying;
  const shouldRun =
    playing &&
    $nowPlayingOpened &&
    $nowPlayingTab === "lyrics" &&
    !$isDocumentHidden &&
    Boolean(words && words.length > 0 && activeEl);

  if (!shouldRun || !words || !activeEl) return;

  const nextLineTimeMs = activeIdx + 1 < syncedLines.length ? syncedLines[activeIdx + 1].timeMs : null;

  const tickSweep = () => {
    wordSweepRaf = 0;
    const elapsedMs = Math.min(1150, performance.now() - lastJsSampleAt);
    const liveMs = Math.max(0, lastJsSampleMs + elapsedMs + userLyricsOffsetMs);
    const spans = activeEl.querySelectorAll<HTMLElement>("[data-word-idx]");
    for (const span of spans) {
      const wi = Number(span.dataset.wordIdx);
      if (!Number.isFinite(wi)) continue;
      const p = computeEnhancedWordProgress(words, wi, liveMs, nextLineTimeMs);
      span.style.setProperty("--word-p", p.toFixed(3));
      const nextState = p <= 0 ? "future" : p >= 1 ? "past" : "active";
      if (span.dataset.wordState !== nextState) {
        span.dataset.wordState = nextState;
      }
    }
    wordSweepRaf = requestAnimationFrame(tickSweep);
  };

  wordSweepRaf = requestAnimationFrame(tickSweep);

  return () => {
    if (wordSweepRaf) {
      cancelAnimationFrame(wordSweepRaf);
      wordSweepRaf = 0;
    }
  };
});

const displayPlainLyrics = $derived(
  lyrics?.plain
    ? showRomanized
      ? lyrics.plain.split("\n").map((l) => romanizeLine(l)).join("\n")
      : lyrics.plain
    : "",
);

$effect(() => {
  if (!$nowPlayingOpened || $nowPlayingTab !== "lyrics") return;
  if (!pathFile) {
    lyricsStatus = "idle";
    lyrics = null;
    syncedLines = [];
    return;
  }
  fetchLyrics(pathFile);
});

async function fetchLyrics(path: string) {
  lyricsStatus = "loading";
  lyricsError = null;
  lyrics = null;
  syncedLines = [];
  lastScrolledIndex = -1;
  try {
    const result = await getLyrics(path);
    if (path !== pathFile) return;
    applyLyrics(result);
  } catch (e) {
    if (path !== pathFile) return;
    lyricsStatus = "error";
    lyricsError = String(e ?? $t("lyrics.unknown_error"));
  }
}

async function handleRefreshLyrics() {
  if (!pathFile || isRefreshing) return;
  isRefreshing = true;
  lyricsError = null;
  const path = pathFile;
  try {
    const result = await refreshLyrics(path);
    if (path !== pathFile) return;
    applyLyrics(result);
  } catch (e) {
    lyricsStatus = "error";
    lyricsError = String(e ?? $t("lyrics.unknown_error"));
  } finally {
    isRefreshing = false;
  }
}

function applyLyrics(result: Lyrics | null) {
  lyrics = result;
  if (!result || result.source === "none" || (!result.plain && !result.synced)) {
    lyricsStatus = "empty";
    return;
  }
  if (result.synced) {
    syncedLines = parseLrc(result.synced);
  }
  lyricsStatus = "ready";
}

$effect(() => {
  const idx = activeLineIndex;
  if ($nowPlayingTab !== "lyrics" || lyricsStatus !== "ready" || syncedLines.length === 0 || idx < 0) return;
  if (!lyricsScrollEl) return;

  const el = lineRefs[idx];
  if (!el) {
    lastScrolledIndex = idx;
    return;
  }

  const isSeek = Math.abs(idx - lastScrolledIndex) > 3 || lastScrolledIndex === -1;
  lastScrolledIndex = idx;

  // Never fight manual wheel/trackpad scrolling on the lyrics pane
  if (!isSeek && Date.now() < userScrollingLyricsUntil) return;

  // Frame active lyric slightly above center (~42% from top of scroll viewport)
  const containerRect = lyricsScrollEl.getBoundingClientRect();
  const elRect = el.getBoundingClientRect();
  const targetTop =
    lyricsScrollEl.scrollTop +
    (elRect.top - containerRect.top) -
    lyricsScrollEl.clientHeight * 0.42 +
    elRect.height / 2;

  lyricsScrollEl.scrollTo({
    top: Math.max(0, targetTop),
    behavior: isSeek ? "instant" : "smooth",
  });
});

function handleSeekToLine(timeMs: number) {
  playerService.seekTo(timeMs / 1000);
}
</script>

<svelte:window onkeydown={handleKeydown} />

{#if panelRendered}
  <div
    class="sonora-immersive absolute inset-0 z-20 flex flex-col overflow-hidden"
    class:sonora-immersive-open={openTransition}
    role="region"
    aria-label="Now Playing and Queue"
  >
    <!-- Static ambient artwork backdrop behind Obsidian canvas (unmounted in Low Power Mode) -->
    {#if $perfMode !== "low-power"}
      <div class="sonora-immersive-backdrop absolute inset-0 z-0 overflow-hidden pointer-events-none">
        {#if bgCoverChemin}
          <BlurredCover
            path={bgCoverChemin}
            saturation={1.95}
            flou={4}
            rayon={48}
            class="sonora-immersive-backdrop-img absolute -inset-[12%] w-[124%] h-[124%] object-cover"
          />
        {:else if bgCoverSrc}
          <img
            src={bgCoverSrc}
            alt=""
            class="sonora-immersive-backdrop-img absolute -inset-[12%] w-[124%] h-[124%] object-cover"
          />
        {:else}
          <div class="sonora-immersive-fallback-glow w-full h-full"></div>
        {/if}
        <div class="sonora-immersive-scrim absolute inset-0"></div>
      </div>
    {/if}

    <!-- Main two-column immersive workspace stage -->
    <div class="relative z-10 flex-1 min-h-0 px-6 md:px-10 py-6 md:py-8 grid grid-cols-1 lg:grid-cols-[minmax(320px,0.92fr)_minmax(380px,1.08fr)] gap-6 lg:gap-10 max-w-[1440px] w-full mx-auto items-center">
      <!-- ═══ LEFT PANE : Sharp Album Artwork & Liquid Glass Controls ═══ -->
      <section class="flex flex-col items-center justify-center min-w-0 w-full max-w-[440px] mx-auto">
        <!-- Sharp full-color high-res album artwork with subtle ambient cover halo (unmounted in Low Power Mode) -->
        <div class="relative w-full max-w-[330px] xl:max-w-[360px]">
          {#if $perfMode !== "low-power"}
            <div
              class="sonora-art-halo pointer-events-none absolute -inset-10 rounded-full"
              aria-hidden="true"
              style:background-image={bgCoverSrc ? `url("${bgCoverSrc}")` : undefined}
            ></div>
          {/if}
          <div class="sonora-stage-art sonora-art-tilt relative w-full aspect-square rounded-[16px] overflow-hidden bg-(--np-art-bg) shadow-[0_24px_56px_rgba(0,0,0,0.28)] dark:shadow-[0_28px_64px_rgba(0,0,0,0.62)]">
            <CoverImg
              path={sharpCoverPath}
              size="full"
              alt={trackTitle}
              class="w-full h-full object-cover"
            />
            {#if $perfMode !== "low-power"}
              <div class="sonora-art-specular pointer-events-none absolute inset-0 rounded-[16px]"></div>
            {/if}
            <div class="pointer-events-none absolute inset-0 rounded-[16px] shadow-[inset_0_0_0_1px_rgba(15,23,42,0.10)] dark:shadow-[inset_0_0_0_1px_rgba(255,255,255,0.12)]"></div>
          </div>
        </div>

        <div class="sonora-stage-meta w-full flex flex-col items-center">
          <!-- Editorial Title & Metadata -->
          <div class="w-full mt-6 text-center px-2">
            <h2 class="font-display text-[24px] md:text-[27px] font-semibold leading-tight tracking-[-0.02em] text-(--np-tx) truncate" title={trackTitle}>
              {hasTrack ? trackTitle : $t("player.no_track")}
            </h2>
            <p class="mt-1.5 text-[14px] font-medium text-(--np-tx2) truncate">
              {hasTrack ? trackArtist : "—"}
              {#if trackAlbum}
                <span class="text-(--np-mu)"> · {trackAlbum}</span>
              {/if}
              {#if trackYear}
                <span class="text-(--np-mu) tabular-nums"> ({trackYear})</span>
              {/if}
            </p>
          </div>

          <!-- Seek bar + Tabular timestamps -->
          <div class="w-full mt-5 px-1">
            <PlayerProgressBar
              variant="immersive"
              position={jsPositionPercent}
              marks={duration ? listeChapitres.map((c) => (c.start / duration) * 100) : []}
              onseek={handleSeek}
            />
            <div class="mt-1.5 flex items-center justify-between text-[12px] font-medium tabular-nums text-(--np-mu)">
              <span>{minutesSeconds(jsPosition)}</span>
              <span>{minutesSeconds(duration)}</span>
            </div>
          </div>

          <!-- Liquid Glass Transport Cluster -->
          <div class="mt-4 flex items-center justify-center gap-2.5">
            <button
              type="button"
              class="sonora-immersive-icon-btn w-10 h-10 rounded-full flex items-center justify-center cursor-pointer {$orderMode !== 'normal' ? 'text-(--np-accent-tx) is-active' : 'text-(--np-tx2)'}"
              title={orderModeLabel($orderMode)}
              aria-label={orderModeLabel($orderMode)}
              aria-pressed={$orderMode !== "normal"}
              onclick={handleCycleOrderMode}
            >
              {#if $orderMode === "most_played"}
                <Icon icon="lucide:trending-up" width={18} />
              {:else}
                <Icon icon="material-symbols-light:shuffle-rounded" width={21} />
              {/if}
            </button>

            <button
              type="button"
              class="sonora-immersive-icon-btn w-11 h-11 rounded-full flex items-center justify-center cursor-pointer text-(--np-tx)"
              title={$t("player.prev")}
              aria-label={$t("player.prev")}
              onclick={() => playerService.prevTrack()}
            >
              <Icon icon="material-symbols-light:skip-previous-rounded" width={30} />
            </button>

            <button
              type="button"
              class="sonora-immersive-play relative w-14 h-14 mx-1.5 rounded-full flex items-center justify-center cursor-pointer"
              title={enAttente ? $t("player.preparing") : isPlaying ? $t("player.pause") : $t("player.play")}
              aria-label={isPlaying ? $t("player.pause") : $t("player.play")}
              aria-busy={enAttente}
              onclick={() => playerService.handleTogglePlay()}
            >
              <Icon
                icon={isPlaying ? "material-symbols-light:pause-rounded" : "material-symbols-light:play-arrow-rounded"}
                width={34}
              />
              <LoadingRing actif={enAttente} />
            </button>

            <button
              type="button"
              class="sonora-immersive-icon-btn w-11 h-11 rounded-full flex items-center justify-center cursor-pointer text-(--np-tx)"
              title={$t("player.next")}
              aria-label={$t("player.next")}
              onclick={() => playerService.nextTrack()}
            >
              <Icon icon="material-symbols-light:skip-next-rounded" width={30} />
            </button>

            <button
              type="button"
              class="sonora-immersive-icon-btn w-10 h-10 rounded-full flex items-center justify-center cursor-pointer {$queueState.repeatMode !== 'off' ? 'text-(--np-accent-tx) is-active' : 'text-(--np-tx2)'}"
              title={libelleRepetition}
              aria-label={libelleRepetition}
              onclick={() =>
                queueState.setRepeatMode(
                  repetitions[(repetitions.indexOf($queueState.repeatMode) + 1) % 3],
                )
              }
            >
              <Icon
                icon={$queueState.repeatMode === "one" ? "material-symbols-light:repeat-one-rounded" : "material-symbols-light:repeat-rounded"}
                width={21}
              />
            </button>

            {#if hasTrack && pathFile && !episode}
              {@const aime = $liked.paths.has(pathFile)}
              <button
                type="button"
                class="sonora-immersive-icon-btn w-10 h-10 rounded-full flex items-center justify-center cursor-pointer {aime ? 'text-rose-600 dark:text-[#DCA8B4] is-active' : 'text-(--np-tx2)'}"
                title={$t("player.like")}
                aria-label={$t("player.like")}
                aria-pressed={aime}
                onclick={() => pathFile && liked.toggle(pathFile)}
              >
                <Icon
                  icon={aime ? "material-symbols-light:favorite-rounded" : "material-symbols-light:favorite-outline-rounded"}
                  width={21}
                />
              </button>
            {/if}
          </div>

          <!-- Slim secondary control row: volume mute/slider, -10s/+10s seek, stop -->
          <div class="mt-3 flex items-center justify-center gap-2 w-full max-w-[330px] text-(--np-tx2)">
            <button
              type="button"
              onclick={() => playerService.seekTo(Math.max(0, jsPosition - 10))}
              disabled={!hasTrack}
              title={$t("player.back10")}
              aria-label={$t("player.back10")}
              class="sonora-needle-btn w-7.5 h-7.5 rounded-full flex items-center justify-center cursor-pointer hover:text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-35 disabled:cursor-default"
            >
              <Icon icon="material-symbols-light:replay-10-rounded" width={19} />
            </button>

            <button
              type="button"
              onclick={() => duration && playerService.seekTo(Math.min(duration, jsPosition + 10))}
              disabled={!hasTrack || !duration}
              title={$t("player.fwd10")}
              aria-label={$t("player.fwd10")}
              class="sonora-needle-btn w-7.5 h-7.5 rounded-full flex items-center justify-center cursor-pointer hover:text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-35 disabled:cursor-default"
            >
              <Icon icon="material-symbols-light:forward-10-rounded" width={19} />
            </button>

            <button
              type="button"
              onclick={() => playerService.stopPlay()}
              disabled={!hasTrack}
              title={$t("player.stop")}
              aria-label={$t("player.stop")}
              class="sonora-needle-btn w-7.5 h-7.5 rounded-full flex items-center justify-center cursor-pointer hover:text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-35 disabled:cursor-default"
            >
              <Icon icon="material-symbols-light:stop-outline-rounded" width={19} />
            </button>

            <span class="w-px h-3.5 bg-(--np-divider) mx-0.5 shrink-0"></span>

            <div
              class="inline-flex items-center gap-1.5 flex-1 min-w-0"
              use:volumeWheel={{ getValue: () => $volume }}
            >
              <button
                type="button"
                onclick={toggleMuteVolume}
                title={$volume === 0 ? "Unmute" : "Mute"}
                aria-label={$volume === 0 ? "Unmute" : "Mute"}
                class="sonora-needle-btn w-7.5 h-7.5 shrink-0 rounded-full flex items-center justify-center cursor-pointer hover:text-(--np-tx) hover:bg-(--np-row-hover)"
              >
                <Icon
                  icon={$volume === 0
                    ? "material-symbols-light:volume-off-rounded"
                    : $volume < 45
                      ? "material-symbols-light:volume-down-rounded"
                      : "material-symbols-light:volume-up-rounded"}
                  width={18}
                />
              </button>

              <input
                type="range"
                min="0"
                max="100"
                step="0.1"
                value={$volume}
                aria-label="Volume"
                oninput={(e) => applyVolume(Number((e.currentTarget as HTMLInputElement).value))}
                onchange={() => flushVolume()}
                onpointerup={() => flushVolume()}
                class="sonora-np-volume flex-1 min-w-[72px] max-w-[120px] cursor-pointer"
                style="--vol-pct: {$volume}%;"
              />
              <span class="min-w-[3.4ch] text-right text-[11px] font-medium tabular-nums text-(--np-mu) shrink-0">
                {Math.round($volume)}%
              </span>
            </div>
          </div>

          <!-- Technical audiophile strip subtly anchored below transport controls -->
          {#if specSummary || debitTaille || chaine || nomSortie}
            <div class="mt-4 flex flex-wrap items-center justify-center gap-1.5">
              {#if specSummary}
                <span class="sonora-immersive-chip inline-flex items-center gap-1.5 px-3 py-1 rounded-full text-[11.5px] font-medium tabular-nums text-(--np-tx)">
                  <span class="w-1.5 h-1.5 rounded-full bg-(--acc-600,#A88450) dark:bg-(--acc-500,#D6BE96)"></span>
                  <span>{specSummary}</span>
                  {#if debitTaille}
                    <span class="text-(--np-mu)">·</span>
                    <span class="text-(--np-tx2)">{debitTaille}</span>
                  {/if}
                </span>
              {/if}
              {#if chaine && !$networkPlayerStore.selected}
                <span class="sonora-immersive-chip inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium text-(--np-accent-tx)">
                  <span class="w-1.5 h-1.5 rounded-full bg-current"></span>
                  <span>{$t(chaine.cle)}</span>
                </span>
              {/if}
              {#if surWindows && wasapiConfigured && !$playbackPipelineStore?.repli && !$networkPlayerStore.selected}
                <span class="sonora-immersive-chip inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium text-emerald-700 dark:text-[#A4C8B4]">
                  <span class="w-1.5 h-1.5 rounded-full bg-current"></span>
                  <span>WASAPI</span>
                </span>
              {/if}
              {#if $networkPlayerStore.selected}
                <span class="sonora-immersive-chip inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium text-(--np-tx2) max-w-48">
                  <Icon icon="lucide:radio" width={12} class="shrink-0" />
                  <span class="truncate">{$networkPlayerStore.selected.name}</span>
                </span>
              {:else if nomSortie}
                <span class="sonora-immersive-chip inline-flex items-center gap-1.5 px-2.5 py-1 rounded-full text-[11px] font-medium text-(--np-tx2) max-w-48">
                  <Icon icon="material-symbols-light:speaker-outline-rounded" width={13} class="shrink-0" />
                  <span class="truncate">{nomSortie}</span>
                </span>
              {/if}
            </div>
          {/if}
        </div>
      </section>

      <!-- ═══ RIGHT PANE : Detached Liquid Glass Queue / Borderless Lyrics Stage ═══ -->
      <section
        class="sonora-immersive-panel sonora-stage-panel flex flex-col h-[52vh] lg:h-[min(76vh,700px)] min-h-[340px] w-full overflow-hidden"
        class:is-lyrics-mode={$nowPlayingTab === "lyrics"}
      >
        <!-- Card Header: Capsule Tab Switcher + Contextual Actions -->
        <div class="flex items-center justify-between gap-3 px-5 pt-4 pb-3.5 border-b border-(--np-divider) shrink-0">
          <!-- Liquid Glass Queue | Lyrics capsule with gliding pill -->
          <div
            class="sonora-tab-capsule relative grid grid-cols-2 p-1 rounded-full"
            role="tablist"
            aria-label="Queue or Lyrics"
          >
            <span
              class="sonora-tab-indicator absolute top-1 bottom-1 left-1 w-[calc(50%-4px)] rounded-full pointer-events-none"
              style:transform={$nowPlayingTab === "lyrics" ? "translateX(100%)" : "translateX(0%)"}
            ></span>

            <button
              type="button"
              role="tab"
              aria-selected={$nowPlayingTab === "queue"}
              onclick={() => setNowPlayingTab("queue")}
              class="relative z-10 flex items-center justify-center gap-1.5 px-4 py-1.5 rounded-full text-[13px] font-medium cursor-pointer transition-colors duration-180
                     {$nowPlayingTab === 'queue' ? 'text-(--np-tx)' : 'text-(--np-mu) hover:text-(--np-tx)'}"
            >
              <Icon icon="lucide:list-music" width={14} />
              <span>{$t("player.queue")}</span>
            </button>

            <button
              type="button"
              role="tab"
              aria-selected={$nowPlayingTab === "lyrics"}
              onclick={() => setNowPlayingTab("lyrics")}
              class="relative z-10 flex items-center justify-center gap-1.5 px-4 py-1.5 rounded-full text-[13px] font-medium cursor-pointer transition-colors duration-180
                     {$nowPlayingTab === 'lyrics' ? 'text-(--np-tx)' : 'text-(--np-mu) hover:text-(--np-tx)'}"
            >
              <Icon icon="lucide:mic-vocal" width={14} />
              <span>{$t("player.lyrics")}</span>
            </button>
          </div>

          <!-- Contextual controls -->
          <div class="flex items-center gap-1.5 shrink-0">
            {#if $nowPlayingTab === "queue"}
              <span class="text-[12px] font-medium tabular-nums text-(--np-mu) mr-0.5">
                {upcomingTracks.length} up next
              </span>
              {#if upcomingTracks.length > 0}
                <button
                  type="button"
                  onclick={() => queueState.clearUpcoming()}
                  class="px-2.5 py-1.5 rounded-full text-[12px] font-medium text-(--np-tx2) hover:text-(--np-tx) hover:bg-(--np-row-hover) cursor-pointer transition-colors"
                >
                  Clear
                </button>
              {/if}
              <!-- Compact Library Folder Picker -->
              <div class="relative" bind:this={folderWrapEl}>
                <button
                  type="button"
                  onclick={toggleFolderMenu}
                  aria-expanded={folderMenuOpen}
                  aria-label="Queue folder"
                  title="Queue folder"
                  class="w-8 h-8 rounded-full flex items-center justify-center cursor-pointer transition-colors
                         {folderMenuOpen ? 'bg-(--np-tab-ind-bg) text-(--np-accent-tx)' : 'text-(--np-tx2) hover:text-(--np-tx) hover:bg-(--np-row-hover)'}"
                >
                  <Icon icon="lucide:folder-plus" width={15} />
                </button>

                {#if folderMenuOpen}
                  <div
                    role="dialog"
                    aria-label="Queue library folder"
                    class="sonora-folder-popover absolute right-0 top-full mt-2 w-[300px] max-h-[250px] flex flex-col rounded-[16px] overflow-hidden z-40"
                  >
                    <div class="px-3.5 pt-3 pb-2 border-b border-(--np-divider) shrink-0">
                      <span class="text-[10.5px] font-semibold uppercase tracking-[0.07em] text-(--np-eyebrow)">
                        Queue Folder
                      </span>
                    </div>

                    <div class="overflow-y-auto scrollbar-app p-1.5 space-y-0.5">
                      {#if folderLoading}
                        <div class="px-3 py-6 text-center text-[12px] text-(--np-mu)">
                          Loading folders…
                        </div>
                      {:else if folderGroups.length === 0}
                        <div class="px-3 py-6 text-center text-[12px] text-(--np-mu)">
                          No indexed folders found.
                        </div>
                      {:else}
                        {#each folderGroups as group (group.path)}
                          <div class="flex items-center gap-2 px-2.5 py-2 rounded-[10px] hover:bg-(--np-row-hover) transition-colors">
                            <Icon
                              icon="lucide:folder"
                              width={14}
                              class="shrink-0 {group.isCurrent ? 'text-(--np-accent-tx)' : 'text-(--np-mu)'}"
                            />
                            <div class="min-w-0 flex-1">
                              <div class="flex items-center gap-1.5 min-w-0">
                                <span class="text-[12.5px] font-medium text-(--np-tx) truncate">{group.name}</span>
                                {#if group.isCurrent}
                                  <span class="shrink-0 px-1.5 py-px rounded text-[9.5px] font-semibold uppercase tracking-[0.04em] bg-[#C9A779]/20 text-(--np-accent-tx)">
                                    Now
                                  </span>
                                {/if}
                              </div>
                              <div class="text-[11px] tabular-nums text-(--np-mu)">
                                {group.tracks.length} {group.tracks.length === 1 ? "track" : "tracks"}
                              </div>
                            </div>
                            <button
                              type="button"
                              onclick={() => handleReplaceWithFolder(group)}
                              title="Replace Up Next"
                              class="shrink-0 px-2 py-1 rounded-md text-[11px] font-medium text-(--np-tx2) hover:text-(--np-tx) hover:bg-white/10 cursor-pointer transition-colors"
                            >
                              Replace
                            </button>
                            <button
                              type="button"
                              onclick={() => handleAppendFolder(group)}
                              title="Add to end"
                              aria-label="Add {group.name} to end"
                              class="shrink-0 w-7 h-7 rounded-md flex items-center justify-center text-(--np-accent-tx) hover:bg-[#C9A779]/18 cursor-pointer transition-colors"
                            >
                              <Icon icon="lucide:plus" width={14} />
                            </button>
                          </div>
                        {/each}
                      {/if}
                    </div>
                  </div>
                {/if}
              </div>
            {:else}
              {#if lyricsStatus === "ready" && lyricsHasIndic}
                <button
                  type="button"
                  onclick={toggleRomanize}
                  aria-pressed={romanizeEnabled}
                  title="Transliterate lyrics into English letters"
                  class="sonora-romanize-pill inline-flex items-center gap-1 px-2.5 py-1 rounded-full text-[11px] font-medium cursor-pointer"
                  class:is-active={romanizeEnabled}
                >
                  <span class="font-semibold">Aa</span>
                  <span>Romanize</span>
                </button>
              {/if}
              {#if lyricsStatus === "ready" && syncedLines.length > 0}
                <div class="relative" bind:this={offsetWrapEl}>
                  <button
                    type="button"
                    onclick={() => (offsetMenuOpen = !offsetMenuOpen)}
                    aria-expanded={offsetMenuOpen}
                    aria-label="Lyrics sync offset"
                    title="Lyrics sync offset (compensate HDMI/TV audio latency)"
                    class="sonora-offset-pill inline-flex items-center justify-center min-w-[50px] px-2 py-1 rounded-full text-[11px] font-medium tabular-nums cursor-pointer
                           {userLyricsOffsetMs !== 0 || offsetMenuOpen
                             ? 'is-active'
                             : ''}"
                  >
                    {formatOffsetMs(userLyricsOffsetMs)}
                  </button>

                  {#if offsetMenuOpen}
                    <div
                      role="dialog"
                      aria-label="Lyrics sync offset"
                      class="sonora-offset-popover absolute right-0 top-full mt-2 w-[236px] rounded-[14px] p-3 z-40 select-none"
                    >
                      <div class="flex items-center justify-between gap-2">
                        <span class="text-[11px] font-semibold uppercase tracking-[0.06em] text-(--np-eyebrow)">
                          Sync Offset
                        </span>
                        <button
                          type="button"
                          onclick={() => setLyricsOffset(0)}
                          disabled={userLyricsOffsetMs === 0}
                          class="sonora-needle-btn text-[11px] font-medium text-(--np-accent-tx) disabled:opacity-35 disabled:cursor-default cursor-pointer"
                        >
                          Reset
                        </button>
                      </div>

                      <div class="mt-2.5 flex items-center justify-between gap-2">
                        <button
                          type="button"
                          onclick={() => setLyricsOffset(userLyricsOffsetMs - OFFSET_STEP)}
                          disabled={userLyricsOffsetMs <= OFFSET_MIN}
                          aria-label="Delay lyrics 25ms (later)"
                          title="Delay (later)"
                          class="sonora-needle-btn w-8 h-8 rounded-[9px] flex items-center justify-center border border-(--np-capsule-bd) bg-(--np-capsule-bg) text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-35 cursor-pointer"
                        >
                          <Icon icon="lucide:minus" width={14} />
                        </button>

                        <span class="min-w-[74px] text-center text-[13.5px] font-semibold tabular-nums text-(--np-tx)">
                          {formatOffsetMs(userLyricsOffsetMs)}
                        </span>

                        <button
                          type="button"
                          onclick={() => setLyricsOffset(userLyricsOffsetMs + OFFSET_STEP)}
                          disabled={userLyricsOffsetMs >= OFFSET_MAX}
                          aria-label="Advance lyrics 25ms (earlier)"
                          title="Advance (earlier)"
                          class="sonora-needle-btn w-8 h-8 rounded-[9px] flex items-center justify-center border border-(--np-capsule-bd) bg-(--np-capsule-bg) text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-35 cursor-pointer"
                        >
                          <Icon icon="lucide:plus" width={14} />
                        </button>
                      </div>

                      <div class="mt-2 flex items-center justify-between text-[10px] text-(--np-mu)">
                        <span>− Delay (later)</span>
                        <span>+ Advance (earlier)</span>
                      </div>
                    </div>
                  {/if}
                </div>
                <span class="px-2.5 py-1 rounded-full text-[11px] font-medium bg-(--acc-500)/18 text-(--np-accent-tx) border border-(--acc-500)/30">
                  {$t("lyrics.synced")}
                </span>
              {/if}
              {#if lyricsStatus === "ready" || lyricsStatus === "empty"}
                <button
                  type="button"
                  onclick={handleRefreshLyrics}
                  disabled={isRefreshing}
                  aria-label={$t("lyrics.search_again")}
                  title={$t("lyrics.search_again")}
                  class="w-8 h-8 rounded-full flex items-center justify-center cursor-pointer text-(--np-tx2) hover:text-(--np-tx) hover:bg-(--np-row-hover) transition-colors"
                >
                  <Icon icon="lucide:refresh-cw" width={14} class={isRefreshing ? "animate-spin" : ""} />
                </button>
              {/if}
            {/if}
          </div>
        </div>

        <!-- Tab Body (crossfades on switch) -->
        {#key $nowPlayingTab}
          <div class="sonora-tab-content flex-1 min-h-0 flex flex-col">
            {#if $nowPlayingTab === "queue"}
              <div
                bind:this={queueScrollEl}
                class="sonora-queue-scroll flex-1 overflow-y-auto scrollbar-app px-3 pt-3 pb-[14px] space-y-1"
                class:is-queue-dragging={isQueueDragging}
                class:is-queue-flipping={isQueueFlipping}
              >
                {#if queueTrackList.length === 0}
                  <div class="flex flex-col items-center justify-center h-full text-center px-6">
                    <div class="w-12 h-12 rounded-2xl bg-(--np-capsule-bg) flex items-center justify-center mb-3 border border-(--np-capsule-bd)">
                      <Icon icon="lucide:list-music" width={22} class="text-(--np-mu)" />
                    </div>
                    <p class="text-[14px] font-medium text-(--np-tx)">{$t("queue.empty")}</p>
                    <p class="mt-1 text-[12.5px] text-(--np-mu)">Select an album or track to build your listening queue.</p>
                  </div>
                {:else}
                  <!-- Minimal Collapsed-by-Default Played History (above Playing Now) -->
                  {#if previousTracks.length > 0}
                    <div class="px-2 pt-1 pb-1">
                      <button
                        type="button"
                        onclick={() => (historyExpanded = !historyExpanded)}
                        aria-expanded={historyExpanded}
                        class="sonora-history-toggle w-full flex items-center justify-between gap-2 px-2 py-1.5 rounded-[10px] cursor-pointer text-(--np-mu) hover:text-(--np-tx)"
                      >
                        <span class="flex items-center gap-1.5 text-[11px] font-medium tracking-[0.02em]">
                          <Icon icon="lucide:history" width={12} class="opacity-80" />
                          <span>Previous</span>
                          <span class="opacity-60">·</span>
                          <span class="tabular-nums">{previousTracks.length} {previousTracks.length === 1 ? "track" : "tracks"}</span>
                        </span>
                        <Icon
                          icon="lucide:chevron-down"
                          width={13}
                          class="opacity-70 transition-transform duration-200 {historyExpanded ? 'rotate-180' : ''}"
                        />
                      </button>

                      {#if historyExpanded}
                        <div class="mt-1.5 mb-1 space-y-1 opacity-85 hover:opacity-100 transition-opacity">
                          {#each previousTracks as item (item.id)}
                            <button
                              type="button"
                              onclick={() => handlePlayHistoryEntry(item)}
                              class="sonora-queue-row w-full flex items-center gap-3 p-2 rounded-[14px] text-left cursor-pointer"
                            >
                              <div class="w-9 h-9 shrink-0 rounded-[8px] overflow-hidden bg-(--np-art-bg) ring-1 ring-black/8 dark:ring-white/10">
                                <CoverImg path={item.cover ?? "/images/no-cd.png"} alt={item.title} class="w-full h-full object-cover" />
                              </div>
                              <div class="min-w-0 flex-1">
                                <div class="text-[13px] font-medium text-(--np-tx) truncate">{item.title}</div>
                                <div class="text-[11.5px] text-(--np-mu) truncate">{item.artist ?? $t("common.unknown_artist")}</div>
                              </div>
                              <span class="text-[12px] font-medium tabular-nums text-(--np-mu)">
                                {item.duration ? formatTime(item.duration) : "--:--"}
                              </span>
                            </button>
                          {/each}
                        </div>
                      {/if}
                    </div>

                    <div class="px-2 py-1">
                      <div class="sonora-queue-divider h-px w-full"></div>
                    </div>
                  {/if}

                  <!-- Active Track Snapshot Card -->
                  {#if currentQueueTrack}
                    <div class="px-2 pt-1.5 pb-2.5">
                      <div class="flex items-center gap-2 text-[11px] font-semibold uppercase tracking-[0.08em] text-(--np-eyebrow) mb-2 px-1">
                        <span class="w-1.5 h-1.5 rounded-full bg-(--acc-600,#A88450) dark:bg-(--acc-500,#D6BE96) shadow-[0_0_8px_rgba(214,190,150,0.8)]"></span>
                        <span>Playing Now</span>
                      </div>
                      <div class="sonora-playing-now-card relative flex items-center gap-3 p-2.5 pl-3.5 rounded-[14px] overflow-hidden">
                        <span class="sonora-playing-now-bar absolute left-1.5 top-2.5 bottom-2.5 w-0.75 rounded-full" aria-hidden="true"></span>
                        <div class="w-10.5 h-10.5 shrink-0 rounded-[9px] overflow-hidden bg-(--np-art-bg) shadow-[inset_0_0_0_1px_rgba(255,255,255,0.12)]">
                          <CoverImg path={currentQueueTrack.cover ?? "/images/no-cd.png"} alt={currentQueueTrack.title} class="w-full h-full object-cover" />
                        </div>
                        <div class="min-w-0 flex-1">
                          <div class="text-[13.5px] font-semibold text-(--np-tx) truncate">{currentQueueTrack.title}</div>
                          <div class="text-[12px] text-(--np-tx2) truncate">{currentQueueTrack.artist ?? $t("common.unknown_artist")}</div>
                        </div>
                        <span class="text-[12px] font-medium tabular-nums text-(--np-accent-tx) pr-1">
                          {currentQueueTrack.duration ? formatTime(currentQueueTrack.duration) : "--:--"}
                        </span>
                      </div>
                    </div>

                    <!-- Refined Tapered Hairline Divider -->
                    <div class="px-2 py-1">
                      <div class="sonora-queue-divider h-px w-full"></div>
                    </div>
                  {/if}

                  <!-- Up Next Tracks (Drag to Reorder) -->
                  <div class="px-2 pt-2.5">
                    <div class="flex items-center justify-between gap-2 px-1 mb-2">
                      <span class="text-[11px] font-semibold uppercase tracking-[0.08em] text-(--np-eyebrow)">
                        Up Next
                      </span>
                      {#if upcomingTracks.length > 1}
                        <span class="text-[11px] text-(--np-mu) opacity-75">
                          Drag to reorder
                        </span>
                      {/if}
                    </div>

                    {#if upcomingTracks.length === 0}
                      <div class="px-3 py-6 text-center text-[13px] text-(--np-mu)">
                        End of queue reached.
                      </div>
                    {:else}
                      <div bind:this={queueListEl} class="relative space-y-1">
                        {#each upcomingTracks as item, ui (item.track.queueId)}
                          {@const isPlaceholder = dragFromRealIndex === item.realIndex && isQueueDragging}
                          {@const isSettled = settledQueueId === item.track.queueId}
                          {@const shiftY = isQueueDragging ? getRowShiftPx(item.realIndex) : 0}
                          <div
                            data-queue-real-index={item.realIndex}
                            data-queue-id={item.track.queueId}
                            class="sonora-queue-row relative group flex items-center gap-2 p-2 rounded-[14px]"
                            class:sonora-drag-placeholder={isPlaceholder}
                            class:sonora-queue-displaced={isQueueDragging && !isPlaceholder}
                            class:sonora-queue-settled={isSettled}
                            style:transform={isQueueDragging ? `translate3d(0, ${shiftY}px, 0)` : undefined}
                            role="listitem"
                          >
                            <button
                              type="button"
                              onpointerdown={(e) => handleQueuePointerDown(e, item.realIndex, item.track, item.upNextNumber)}
                              class="w-4 shrink-0 flex items-center justify-center text-(--np-mu) opacity-0 group-hover:opacity-75 focus-visible:opacity-100 cursor-grab active:cursor-grabbing touch-none transition-opacity"
                              aria-label="Drag to reorder"
                              title="Drag to reorder"
                            >
                              <Icon icon="lucide:grip-vertical" width={14} />
                            </button>

                            <button
                              type="button"
                              onclick={() => handlePlayQueueIndex(item.realIndex)}
                              class="flex items-center gap-3 min-w-0 flex-1 text-left cursor-pointer"
                            >
                              <span class="w-4 text-center text-[12px] font-medium tabular-nums text-(--np-mu) group-hover:text-(--np-accent-tx)">
                                {item.upNextNumber}
                              </span>
                              <div class="w-10 h-10 shrink-0 rounded-[9px] overflow-hidden bg-(--np-art-bg) ring-1 ring-black/8 dark:ring-white/10">
                                <CoverImg path={item.track.cover ?? "/images/no-cd.png"} alt={item.track.title} class="w-full h-full object-cover" />
                              </div>
                              <div class="min-w-0 flex-1">
                                <div class="text-[13.5px] font-medium text-(--np-tx) truncate">
                                  {item.track.title}
                                </div>
                                <div class="text-[12px] text-(--np-mu) truncate">
                                  {item.track.artist ?? $t("common.unknown_artist")}
                                </div>
                              </div>
                            </button>

                            <div class="flex items-center gap-0.5 opacity-0 group-hover:opacity-100 focus-within:opacity-100 transition-opacity shrink-0">
                              <button
                                type="button"
                                onclick={() => moveQueueItem(item.realIndex, -1)}
                                disabled={ui === 0}
                                aria-label="Move up"
                                title="Move up"
                                class="sonora-needle-btn w-6 h-6 rounded-md flex items-center justify-center text-(--np-mu) hover:text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-25 disabled:cursor-default cursor-pointer"
                              >
                                <Icon icon="lucide:chevron-up" width={13} />
                              </button>
                              <button
                                type="button"
                                onclick={() => moveQueueItem(item.realIndex, 1)}
                                disabled={ui === upcomingTracks.length - 1}
                                aria-label="Move down"
                                title="Move down"
                                class="sonora-needle-btn w-6 h-6 rounded-md flex items-center justify-center text-(--np-mu) hover:text-(--np-tx) hover:bg-(--np-row-hover) disabled:opacity-25 disabled:cursor-default cursor-pointer"
                              >
                                <Icon icon="lucide:chevron-down" width={13} />
                              </button>
                              <button
                                type="button"
                                onclick={() => queueState.removeTrack(item.track.queueId)}
                                aria-label={$t("common.delete")}
                                title={$t("common.delete")}
                                class="sonora-needle-btn w-6 h-6 rounded-md flex items-center justify-center text-(--np-mu) hover:text-(--np-tx) hover:bg-(--np-row-hover) cursor-pointer"
                              >
                                <Icon icon="lucide:x" width={13} />
                              </button>
                            </div>

                            <span class="text-[12px] font-medium tabular-nums text-(--np-mu) shrink-0">
                              {item.track.duration ? formatTime(item.track.duration) : "--:--"}
                            </span>
                          </div>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}
              </div>
            {:else}
              <!-- Lyrics View -->
              <div
                class="sonora-lyrics-scroll flex-1 overflow-y-auto scrollbar-app px-6 py-4"
                bind:this={lyricsScrollEl}
                onwheel={pauseLyricAutoScroll}
                onpointerdown={pauseLyricAutoScroll}
              >
                {#if !pathFile || lyricsStatus === "idle"}
                  <div class="flex flex-col items-center justify-center h-full text-center">
                    <Icon icon="lucide:music" width={34} class="text-(--np-mu) opacity-50 mb-3" />
                    <p class="text-[14px] text-(--np-mu)">{$t("lyrics.no_track")}</p>
                  </div>
                {:else if lyricsStatus === "loading"}
                  <div class="flex flex-col items-center justify-center h-full text-center">
                    <div class="w-11 h-11 rounded-full bg-(--np-capsule-bg) flex items-center justify-center mb-3">
                      <Icon icon="lucide:loader-2" width={19} class="animate-spin text-(--np-tx)" />
                    </div>
                    <p class="text-[14px] text-(--np-tx) font-medium">{$t("lyrics.searching")}</p>
                    <p class="text-[12px] text-(--np-mu) mt-1">{$t("lyrics.searching_desc")}</p>
                  </div>
                {:else if lyricsStatus === "error"}
                  <div class="flex flex-col items-center justify-center h-full text-center px-4">
                    <Icon icon="lucide:wifi-off" width={22} class="text-rose-500 dark:text-[#DCA8B4] mb-3" />
                    <p class="text-[14px] font-medium text-(--np-tx) mb-1">{$t("lyrics.offline")}</p>
                    <p class="text-[12px] text-(--np-mu) mb-4">{lyricsError}</p>
                    <button
                      type="button"
                      onclick={() => pathFile && fetchLyrics(pathFile)}
                      class="px-4 py-1.5 rounded-full text-[12.5px] font-medium bg-(--np-capsule-bg) text-(--np-tx) hover:bg-(--np-row-hover) border border-(--np-capsule-bd) cursor-pointer"
                    >
                      {$t("common.retry")}
                    </button>
                  </div>
                {:else if lyricsStatus === "empty"}
                  <div class="flex flex-col items-center justify-center h-full text-center px-4">
                    <Icon icon="lucide:file-x" width={22} class="text-(--np-mu) mb-3" />
                    <p class="text-[14px] font-medium text-(--np-tx) mb-1">{$t("lyrics.empty")}</p>
                    <p class="text-[12px] text-(--np-mu) mb-4 max-w-65">{$t("lyrics.empty_desc")}</p>
                    <button
                      type="button"
                      onclick={handleRefreshLyrics}
                      class="px-4 py-1.5 rounded-full text-[12.5px] font-medium bg-(--np-capsule-bg) text-(--np-tx) hover:bg-(--np-row-hover) border border-(--np-capsule-bd) cursor-pointer"
                    >
                      {$t("lyrics.search_again")}
                    </button>
                  </div>
                {:else if syncedLines.length > 0}
                  <div class="flex flex-col gap-[1.55rem] py-[18vh]">
                    {#each syncedLines as line, i (i)}
                      {@const words = lineWordsMap[i]}
                      {@const nextLineTimeMs = i + 1 < syncedLines.length ? syncedLines[i + 1].timeMs : null}
                      {@const isActive = i === activeLineIndex}
                      {@const dist = activeLineIndex < 0 ? Math.min(3, i + 1) : Math.min(3, Math.abs(i - activeLineIndex))}
                      <button
                        type="button"
                        bind:this={lineRefs[i]}
                        onclick={() => handleSeekToLine(line.timeMs)}
                        data-dist={dist}
                        class:lyric-active={isActive}
                        class:lyric-past={i < activeLineIndex}
                        class:lyric-future={i > activeLineIndex}
                        class="lyric-line block w-full text-left cursor-pointer px-3 py-1 rounded-[14px]
                               font-display font-bold tracking-[-0.022em]
                               hover:bg-(--np-row-hover)"
                      >
                        {#if isActive && words && words.length > 0}
                          {#each words as word, wi (wi)}{@const progress = computeEnhancedWordProgress(words, wi, currentMs, nextLineTimeMs)}{@const wState = progress <= 0 ? "future" : progress >= 1 ? "past" : "active"}{wi > 0 ? " " : ""}<span
                              data-word-idx={wi}
                              data-word-state={wState}
                              class="lyric-word lyric-word-timed"
                              style:--word-p={progress.toFixed(3)}
                              role="presentation"
                              onclick={(e) => {
                                e.stopPropagation();
                                handleSeekToLine(word.timeMs);
                              }}
                            >{word.text}</span>{/each}
                        {:else}
                          {showRomanized ? romanizeLine(line.text) : (line.text || "♪")}
                        {/if}
                      </button>
                    {/each}
                  </div>
                {:else if lyrics?.plain}
                  <div class="font-display text-[19px] leading-relaxed font-semibold text-(--np-tx) opacity-85 whitespace-pre-line py-8">
                    {displayPlainLyrics}
                  </div>
                {/if}
                {#if lyricsStatus === "ready" && lyrics?.source}
                  <div class="mt-2 pt-3 border-t border-(--np-divider) text-[11.5px] text-(--np-mu)">
                    {SOURCES[lyrics.source] ? $t(SOURCES[lyrics.source]) : lyrics.source}
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/key}
      </section>
    </div>
  </div>
{/if}

{#if dragGhost}
  <div use:portal class="pointer-events-none fixed inset-0 z-[9999]">
    <div
      bind:this={dragGhostEl}
      class="sonora-drag-ghost fixed flex items-center gap-2 p-2 rounded-[14px]"
      style:left="{dragGhost.left}px"
      style:top="{dragGhost.top}px"
      style:width="{dragGhost.width}px"
      style:height="{dragGhost.height}px"
      aria-hidden="true"
    >
      <span class="w-4 shrink-0 flex items-center justify-center text-[#9A7442] dark:text-[#C9A779]">
        <Icon icon="lucide:grip-vertical" width={14} />
      </span>
      <div class="flex items-center gap-3 min-w-0 flex-1">
        <span class="w-4 text-center text-[12px] font-medium tabular-nums text-[#9A7442] dark:text-[#C9A779]">
          {dragGhost.upNextNumber}
        </span>
        <div class="w-10 h-10 shrink-0 rounded-[9px] overflow-hidden bg-black/5 dark:bg-white/6 ring-1 ring-black/10 dark:ring-white/14">
          <CoverImg path={dragGhost.track.cover ?? "/images/no-cd.png"} alt="" class="w-full h-full object-cover" />
        </div>
        <div class="min-w-0 flex-1">
          <div class="text-[13.5px] font-semibold text-[#14161A] dark:text-[#F1F0EC] truncate">
            {dragGhost.track.title}
          </div>
          <div class="text-[12px] text-[#5C6370] dark:text-[#9BA1AC] truncate">
            {dragGhost.track.artist ?? $t("common.unknown_artist")}
          </div>
        </div>
      </div>
      <span class="text-[12px] font-medium tabular-nums text-[#5C6370] dark:text-[#9BA1AC] shrink-0">
        {dragGhost.track.duration ? formatTime(dragGhost.track.duration) : "--:--"}
      </span>
    </div>
  </div>
{/if}
