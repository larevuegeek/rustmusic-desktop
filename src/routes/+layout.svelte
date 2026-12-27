<script lang="ts">
  import { preventNativeContextMenu } from "#lib/helper/tools/nativeContextMenu";
import { initPointerEffects } from "#lib/helper/theme/pointerEffects";
import { t } from "#lib/i18n";
import "../app.css";
import "#lib/icons/preload";
import Sidebar from "#lib/components/sidebar/Sidebar.svelte";
import SwitchTheme from "#lib/components/ui/input/SwitchTheme.svelte";
import Player from "#lib/components/player/Player.svelte";
import ImmersiveNowPlaying from "#lib/components/player/ImmersiveNowPlaying.svelte";
import {
  nowPlayingOpened,
  nowPlayingTab,
  openNowPlaying,
  closeNowPlaying,
} from "#lib/stores/player/nowPlayingOverlay.store";
import AmpRemote from "#lib/components/remote/AmpRemote.svelte";
import Icon from "@iconify/svelte";
import SearchAutocomplete from "#lib/components/search/SearchAutocomplete.svelte";
import Toast from "#lib/components/ui/toast/Toast.svelte";
import UpdateBanner from "#lib/components/updater/UpdateBanner.svelte";
import SupportPrompt from "#lib/components/support/SupportPrompt.svelte";
import { onMount } from "svelte";
import { get } from "svelte/store";
import { invoke } from "@tauri-apps/api/core";
import { profilSelector } from "#lib/stores/profil/profil.store";
import { player } from "#lib/stores/player/player.store";
import ProfilSelectorInput from "#lib/components/header/ProfilSelectorInput.svelte"
import ProfilSelectorPopin from "#lib/components/header/ProfilSelectorPopin.svelte";
import Titlebar from "#lib/components/ui/titlebar/Titlebar.svelte";
import Popin from "#lib/components/ui/popin/Popin.svelte";
import { libraryStore } from "#lib/stores/library/library.store";
import { queueState } from "#lib/stores/queue/queueState.store";
import { playerService } from "#lib/services/player/player.service";
import { importProgressStore } from "#lib/stores/library/importProgress.store";
import { settingsStore } from "#lib/stores/settings/settings.store";
import { sidebarStore } from "#lib/stores/ui/sidebar.store";
import LibraryTabs from "#lib/components/library/common/LibraryTabs.svelte";
import { readPlacement } from "#lib/config/libraryTabs";
import { taskProgressStore } from "#lib/stores/ui/taskProgress.store";
import { artistImageReadyStore } from "#lib/stores/library/artistImageReady.store";
import { initAutoExport } from "#lib/services/playlist/autoExport.service";
import { refreshDlnaStatus } from "#lib/stores/dlna/dlna.store";
import { initPlaybackPipelineListener } from "#lib/stores/player/playbackPipeline.store";
import { networkPlayerStore } from "#lib/stores/audio/networkPlayer.store";
import { ampRemoteStore } from "#lib/stores/audio/ampRemote.store";
import { initBatchListeners } from "#lib/stores/ui/batch.store";
import { initUnavailableDirsListener } from "#lib/stores/library/unavailableDirs.store";
import BatchPanel from "#lib/components/ui/batch/BatchPanel.svelte";
import { trackNotificationService } from "#lib/services/notification/trackNotification.service";
import { mediaControlsService } from "#lib/services/mediaControls/mediaControls.service";
import { initLaunchCommands } from "#lib/services/player/launchCommands.service";
import { artistCheck } from "#lib/stores/library/artistCheck.store";
import { onDestroy } from "svelte";
import { page } from "$app/state";
import { afterNavigate } from "$app/navigation";
import { rememberPage } from "#lib/stores/ui/settingsReturn.store";
import SelectionBar from "#lib/components/ui/selection/SelectionBar.svelte";
import MiniPlayer from "#lib/components/player/MiniPlayer.svelte";
import MicroPlayer from "#lib/components/player/MicroPlayer.svelte";
import { miniPlayerActive, microPlayerActive, ensureNormalSize, toggleMiniPlayer } from "#lib/stores/ui/miniPlayer.store";
import { resolveShortcuts, eventToBinding, findAction, type ShortcutAction } from "#lib/config/shortcuts";
import { applyAccent } from "#lib/helper/theme/accent";
import SleepTimerButton from "#lib/components/player/SleepTimerButton.svelte";
import PerfModeSwitch from "#lib/components/ui/PerfModeSwitch.svelte";
import { perfMode } from "#lib/stores/ui/perfMode.store";
import WhatsNewButton from "#lib/components/whatsnew/WhatsNewButton.svelte";
import { showWhatsNewIfDue } from "#lib/actions/whatsNew/WhatsNewAction";
import { radioPlayer } from "#lib/stores/radio/radioPlayer.store";
import { serverStore } from "#lib/stores/mediaServer/mediaServer.store";
import { fade } from "svelte/transition";
import { openExternalLinks } from "#lib/helper/tools/externalLinks";
import { lecture } from "#lib/stores/player/playback.store";
import { listen } from "@tauri-apps/api/event";
import { preventShiftSelection } from "#lib/helper/tools/shiftSelection";
import { volume, loadVolume, applyVolume } from "#lib/stores/player/volume.store";

// Affichage du bouton sleep timer dans le header (désactivable dans les réglages).
let showSleepTimer = $derived($settingsStore.show_sleep_timer !== 'false');
let showWhatsNew = $derived($settingsStore.show_whats_new_button !== 'false');
let showThemeToggle = $derived($settingsStore.show_theme_toggle !== 'false');
import type { Snippet } from "svelte";

let { children }: { children: Snippet } = $props();

// Sur /settings : mode pleine page — on cache la sidebar app + la barre de
// recherche pour laisser Paramètres prendre toute la largeur. Le Player en
// bas reste visible pour continuer à contrôler la lecture.
let isFullPageRoute = $derived(page.url.pathname.startsWith('/settings'));

// « En haut » comme « Les deux » : la rangée suit partout. Seul « À gauche »
// s'en passe, la barre latérale portant alors les sections.
const tabsEnHaut = $derived(
  !isFullPageRoute && readPlacement($settingsStore.library_tabs_position) !== 'sidebar'
);
const dansLaBibliotheque = $derived(page.url.pathname.startsWith('/library/'));
// Les réglages gèrent eux-mêmes le fondu entre sections : leur navigation reste en place.
// Dans une bibliothèque, son layout reste monté : le fondu des pages se fait dans ce layout.
const cleTransition = $derived(isFullPageRoute ? '/settings' : dansLaBibliotheque ? `/library/${page.params.library_id}` : page.url.pathname);

// L'écran de chargement d'app.html s'efface en fondu une fois le profil prêt (≤800ms max).
$effect(() => {
  if (!$profilSelector.initialized) return;
  const ecran = document.getElementById("demarrage");
  if (!ecran) return;
  const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const showMs = reduced ? 0 : 480;
  const fadeTimer = setTimeout(() => {
    ecran.classList.add("fini");
    setTimeout(() => ecran.remove(), reduced ? 0 : 280);
  }, showMs);
  return () => clearTimeout(fadeTimer);
});

onMount(openExternalLinks);
onMount(() => void loadVolume());

onMount(preventShiftSelection);
onMount(preventNativeContextMenu);

// Reflet spéculaire, bordure réactive, attraction magnétique et tilt pochette (0% GPU au repos).
// Uniquement monté en mode Standard : en Low Power, listeners et calque spotlight sont retirés.
$effect(() => {
  if ($perfMode !== "standard") return;
  try {
    return initPointerEffects();
  } catch (e) {
    console.warn("[pointerEffects] init failed:", e);
  }
});

// Pas de veille automatique tant que la musique joue (réglage) ; l'écran peut s'éteindre.
$effect(() => {
  const joue = $lecture.status === "playing" || ($radioPlayer.station !== null && $radioPlayer.status === "playing");
  const bloquer = joue && $settingsStore.prevent_sleep !== "false";
  invoke("set_sleep_blocked", { bloquer }).catch(() => {});
});

// Mise en veille annoncée (Linux) : pause, pour ne pas laisser la sortie audio ouverte. Au réveil, on reste en pause.
onMount(() => {
  const fin = listen<boolean>("systeme-veille", (e) => {
    if (e.payload && playerService.isPlaying()) playerService.pauseFile();
  });
  return () => { fin.then((f) => f()); };
});

onMount(async () => {
  // Fermée en mode mini, la fenêtre rouvrirait toute petite : plancher et taille d'origine.
  void ensureNormalSize();

  // Sentinelle anti-crash GPU (Linux) : on ne confirme le boot qu'après deux
  // frames réellement peintes. Si le compositing WebKit est cassé (fenêtre
  // blanche), requestAnimationFrame ne fire jamais → la sentinelle reste
  // armée et le prochain lancement basculera en rendu logiciel.
  requestAnimationFrame(() => requestAnimationFrame(() => {
    invoke('notify_ui_ready').catch(() => {});
  }));

  // Les réglages d'abord : ils décident ce que la barre latérale affiche, et
  // l'écran d'attente ne se lève qu'au profil. Chargés après, les raccourcis
  // masqués apparaissaient deux secondes avant de disparaître.
  await settingsStore.init();

  await profilSelector.init();
  await libraryStore.init();
  // Serveurs : pastille verte ou rouge sur les bibliothèques distantes.
  serverStore.watch();
  await queueState.init();
  playerService.init();
  importProgressStore.init();
  taskProgressStore.init();
  // Artistes multiples : progression, bilan, vérification après un scan si l'option est active.
  void artistCheck.init();
  artistImageReadyStore.init();
  initAutoExport();
  showWhatsNewIfDue();

  // Refresh DLNA status (server may have auto-started in Rust setup)
  refreshDlnaStatus();

  // Subscribe to the backend playback-pipeline event so the player status
  // bar can show "source → output" when a conversion happens.
  initPlaybackPipelineListener();
  // Lecteur réseau mémorisé : retrouvé par le moteur au lancement.
  networkPlayerStore.init();
  // Ampli mémorisé : rejoint par le moteur au lancement si la télécommande est active.
  ampRemoteStore.init();
  initBatchListeners();
  // Dossier introuvable au scan : propose de suivre le partage remonté ailleurs.
  void initUnavailableDirsListener();

  // Notif OS sur changement de morceau (cover + titre + artiste).
  // Skip la 1re émission (restore de la queue au démarrage).
  trackNotificationService.init();

  // SMTC / MPRIS / Now Playing — intégration aux contrôles média OS.
  // sync() lit le réglage `system_media_controls` et active/désactive en
  // conséquence. Appel après settingsStore.init() ci-dessus pour avoir la
  // valeur persistée. Erreurs silencieuses (logged) pour ne pas bloquer
  // le démarrage si l'OS refuse (Linux sans D-Bus, etc.).
  mediaControlsService.sync().catch((e) => console.warn('[smtc] sync init failed:', e));

  // WASAPI exclusive — pousser la valeur persistée vers l'atomic global Rust
  // dès le boot pour que le 1er morceau lu utilise déjà la bonne sortie.
  try {
    const wasapiOn = settingsStore.get('wasapi_exclusive') === 'true';
    await invoke('set_wasapi_exclusive_preference', { enabled: wasapiOn });
    const dopOn = settingsStore.get('dsd_dop') === 'true';
    await invoke('set_dop_preference', { enabled: dopOn });
  } catch (e) {
    console.warn('[settings] WASAPI/DoP preference init failed:', e);
  }

  // Le `playback-preparing` event est désormais écouté par taskProgressStore
  // (déjà init plus haut), pas besoin d'un listener dédié.

  // `RustMusic /play`, ou lecture au démarrage : après les préférences de sortie, pour partir sur la bonne.
  initLaunchCommands().catch((e) => console.warn('[startup] commandes de lancement :', e));

  // Scan automatique au démarrage si activé
  if (settingsStore.get('scan_on_startup') === 'true') {
    const lib = get(libraryStore).librarySelected;
    if (lib?.id) {
      invoke('rescan_library', { libraryId: lib.id }).catch(e =>
        console.warn('[startup] Scan auto échoué:', e)
      );
    }
  }

  // Upstream auto-updater disabled for Sonora v1.0.0 so launch never polls rustmusic.dev.
});

onDestroy(() => {
  playerService.destroy();
  importProgressStore.destroy();
  taskProgressStore.destroy();
  trackNotificationService.destroy();
  mediaControlsService.disable().catch(() => {});
});

function goBack() { history.back(); }
function goForward() { history.forward(); }

// Raccourcis clavier globaux
// Page à retrouver en sortant des réglages.
afterNavigate(({ to, from }) => {
  if (to?.url) rememberPage(to.url);
  if (to?.url && from?.url && to.url.pathname !== from.url.pathname) closeNowPlaying();
});

// Couleur d'accent choisie dans Apparence (vide = vert d'origine).
$effect(() => applyAccent($settingsStore.accent_color));

// Seamless translucent header styling while Now Playing is active
$effect(() => {
  if (typeof document === "undefined") return;
  if ($nowPlayingOpened) document.documentElement.setAttribute("data-now-playing", "true");
  else document.documentElement.removeAttribute("data-now-playing");
});

// Touches choisies dans les réglages, sinon celles par défaut.
const shortcuts = $derived(resolveShortcuts($settingsStore.shortcuts));

const shortcutHandlers: Record<ShortcutAction, () => void> = {
  playPause: () => playerService.handleTogglePlay(),
  seekForward: () => playerService.seekTo((get(player).jsPosition ?? 0) + 10),
  seekBackward: () => playerService.seekTo(Math.max(0, (get(player).jsPosition ?? 0) - 10)),
  next: () => playerService.nextTrack(),
  previous: () => playerService.prevTrack(),
  volumeUp: () => applyVolume(get(volume) + 5),
  volumeDown: () => applyVolume(get(volume) - 5),
  mute: () => { invoke('mute').then(loadVolume); },
  search: () => (document.querySelector('input[type="search"]') as HTMLInputElement | null)?.focus(),
  toggleMini: () => { void toggleMiniPlayer(); },
};

function handleKeydown(e: KeyboardEvent) {
  // Ignorer si on est dans un champ, ou sur une glissière qui gère ses flèches
  const target = e.target as HTMLElement;
  const tag = target?.tagName;
  if (tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || target?.getAttribute?.('role') === 'slider') return;

  const binding = eventToBinding(e);
  const action = binding ? findAction(shortcuts, binding) : undefined;
  if (!action) return;
  e.preventDefault();
  shortcutHandlers[action]();
}
</script>

<svelte:window onkeydown={handleKeydown} />


{#if !$profilSelector.initialized}
  <!-- L'écran de chargement d'app.html reste affiché. -->
{:else if $miniPlayerActive}
  <!-- Mode mini-player : la fenêtre est réduite et always-on-top ; le micro n'en garde que la pochette -->
  {#if $microPlayerActive}<MicroPlayer />{:else}<MiniPlayer />{/if}
{:else}
<main class="w-screen h-screen flex flex-col bg-(--c-fond) dark:bg-zinc-950 text-gray-900 dark:text-gray-100 overflow-hidden relative">
  {#if $perfMode === "standard"}
    <div class="sonora-canvas-spotlight pointer-events-none" aria-hidden="true">
      <div class="sonora-canvas-dots-glow pointer-events-none"></div>
    </div>
  {/if}
  <!-- Barre unique : la barre de titre porte la navigation, la recherche et les
       actions. Les pages plein écran (réglages) n'en gardent que la marque. -->
  <Titlebar avecSidebar={!isFullPageRoute}>
    {#if !isFullPageRoute}
      <!-- Burger (mobile) -->
      <button
        onclick={() => sidebarStore.toggle()}
        class="flex md:hidden items-center justify-center w-9 h-9 rounded-lg cursor-pointer transition-colors
               text-neutral-600 dark:text-neutral-300 hover:bg-neutral-200/60 dark:hover:bg-white/8"
        aria-label={$t("common.menu")}
      >
        <Icon icon={$sidebarStore.open ? "lucide:x" : "lucide:menu"} class="h-5 w-5" />
      </button>

      <div class="hidden sm:flex items-center gap-0.5">
        {#each [
          { action: goBack, icone: "heroicons:chevron-left", label: "Retour" },
          { action: goForward, icone: "heroicons:chevron-right", label: "Suivant" },
        ] as nav (nav.label)}
          <button
            onclick={nav.action}
            class="flex items-center justify-center w-8 h-8 rounded-lg cursor-pointer transition-colors
                   text-[#1a1c1a] dark:text-neutral-400 hover:text-black dark:hover:text-white
                   hover:bg-[#e5e1d8] dark:hover:bg-white/8"
            aria-label={nav.label}
            title={nav.label}
          >
            <Icon icon={nav.icone} class="h-5 w-5" />
          </button>
        {/each}
      </div>

      <!-- La recherche passe avant le reste : nom du profil et « Ctrl K » cèdent d'abord. -->
      <div class="flex-1 min-w-28 max-w-140">
        <SearchAutocomplete />
      </div>

      <div
        class="sonora-mode-switcher relative shrink-0 grid grid-cols-2 p-1 rounded-full"
        role="tablist"
        aria-label="Workspace mode"
      >
        <span
          class="sonora-mode-indicator absolute top-1 bottom-1 left-1 w-[calc(50%-4px)] rounded-full pointer-events-none"
          style:transform={$nowPlayingOpened ? "translateX(100%)" : "translateX(0%)"}
        ></span>
        <button
          type="button"
          role="tab"
          aria-selected={!$nowPlayingOpened}
          onclick={closeNowPlaying}
          title="Library"
          class="sonora-mode-tab relative z-10 flex items-center justify-center gap-1.5 h-7 px-2.5 sm:px-3 rounded-full text-[12px] font-medium whitespace-nowrap cursor-pointer {!$nowPlayingOpened ? 'is-active' : ''}"
        >
          <Icon icon="lucide:disc-3" width={14} />
          <span class="hidden md:inline">Library</span>
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={$nowPlayingOpened}
          onclick={() => openNowPlaying($nowPlayingTab)}
          title="Now Playing"
          class="sonora-mode-tab relative z-10 flex items-center justify-center gap-1.5 h-7 px-2.5 sm:px-3 rounded-full text-[12px] font-medium whitespace-nowrap cursor-pointer {$nowPlayingOpened ? 'is-active' : ''}"
        >
          <Icon icon="lucide:audio-lines" width={14} />
          <span class="hidden sm:inline">Now Playing</span>
        </button>
      </div>

      <div class="ml-auto shrink-0 flex items-center gap-1 md:gap-2">
        {#if showSleepTimer}
          <SleepTimerButton />
        {/if}
        {#if showWhatsNew}<WhatsNewButton />{/if}
        <PerfModeSwitch />
        {#if showThemeToggle}<SwitchTheme />{/if}
        <ProfilSelectorInput />
      </div>
    {/if}
  </Titlebar>
  <div class="relative z-1 flex-1 min-h-0 flex flex-col overflow-x-clip bg-transparent">
    <div
      class="sonora-workspace-stage flex-1 min-h-0 flex flex-col overflow-x-clip"
      class:sonora-workspace-receded={$nowPlayingOpened}
      inert={$nowPlayingOpened}
    >
      <div class="flex grow min-h-0 overflow-hidden relative z-10">

        <!-- ═══ SIDEBAR : fixe sur desktop, overlay sur mobile ═══ -->

        <!-- Backdrop mobile (ferme la sidebar au clic) -->
        {#if $sidebarStore.open && !isFullPageRoute}
          <button
            type="button"
            class="fixed inset-0 z-30 bg-black/50 backdrop-blur-sm cursor-default
                   md:hidden"
            onclick={() => sidebarStore.close()}
            aria-label={$t("menu.close_menu")}
          ></button>
        {/if}

        <!-- Sidebar app (cachée en mode pleine page /settings) -->
        {#if !isFullPageRoute}
          <div class="
            fixed md:relative {$sidebarStore.open ? 'z-50' : 'z-10'} md:z-10
            h-full
            transition-transform duration-300 ease-out
            {$sidebarStore.open ? 'translate-x-0' : '-translate-x-full md:translate-x-0'}
          ">
            <Sidebar />
          </div>
        {/if}

        <!-- ═══ CONTENU PRINCIPAL ═══ -->
        <div class="grow overflow-hidden flex flex-col min-w-0">

          <!-- Accueil et sections en haut (« en haut » ou « les deux ») ; commandes de vue dans la bibliothèque seulement. -->
          {#if tabsEnHaut}
            <div class="shrink-0 px-3 md:px-6 py-2
                        bg-neutral-100/50 dark:bg-white/2
                        border-y border-neutral-200/60 dark:border-white/6">
              <!-- Les commandes de vue et de sélection vivent dans chaque page, plus dans cette ligne. -->
              <LibraryTabs libraryId={($libraryStore.librarySelected?.id as number | undefined) ?? null} />
            </div>
          {/if}

          <!-- Contenu scrollable avec transition -->
          <div class="flex-1 overflow-hidden">
            {#key cleTransition}
              <div class="h-full" in:fade={{ duration: 120, delay: 60 }}>
                {@render children()}
              </div>
            {/key}
          </div>
        </div>
      </div>

      <Player />
    </div>

    <ImmersiveNowPlaying />
  </div>

  <AmpRemote />
  <SelectionBar />
  <Toast />
  <UpdateBanner />
  <SupportPrompt />
  <Popin />
  <!-- Panneau flottant : un lot peut durer des minutes, l'application doit
       rester utilisable pendant ce temps. -->
  <BatchPanel />
  <ProfilSelectorPopin />
</main>
{/if}
