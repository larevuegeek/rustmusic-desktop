<script lang="ts">
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import Icon from "@iconify/svelte";
  import { settingsStore } from "#lib/stores/settings/settings.store";
  import { toggleMiniPlayer } from "#lib/stores/ui/miniPlayer.store";
  import { t } from "#lib/i18n";
  import { detectOS } from "#lib/helper/tools/osDetection";
  import LogoRustMusic from "#lib/components/ui/logo/LogoRustMusic.svelte";
  import SidebarButton from "#lib/components/sidebar/SidebarButton.svelte";
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { closeNowPlaying, nowPlayingOpened } from "#lib/stores/player/nowPlayingOverlay.store";
  import { toasts } from "#lib/stores/ui/toast.store";
  import { portal } from "#lib/helper/portal";
  import type { Snippet } from "svelte";

  /**
   * Barre unique : marque, puis ce que fournit la page (navigation, recherche,
   * actions), puis les contrôles de fenêtre. `avecSidebar` : le bouton pour
   * replier la barre latérale suit le logo.
   */
  let { avecSidebar = false, children }: { avecSidebar?: boolean; children?: Snippet } = $props();

  const appWindow = getCurrentWindow();

  let isMaximized = $state(false);
  let isFullscreen = $state(false);
  let osDetected = detectOS();

  let minimizeToTray = $derived($settingsStore.minimize_to_tray === 'true');
  let replie = $derived($settingsStore.sidebar_collapsed === 'true');

  // Style résolu : 'auto' → en fonction de l'OS, sinon valeur explicite
  let effectiveStyle = $derived.by<'macos' | 'windows' | 'linux'>(() => {
    const setting = $settingsStore.window_controls_style;
    if (setting === 'macos' || setting === 'windows' || setting === 'linux') return setting;
    // 'auto' : Mac → traffic lights, Linux → boutons ronds GNOME, sinon → Windows
    if (osDetected === 'macos') return 'macos';
    if (osDetected === 'linux') return 'linux';
    return 'windows';
  });

  // Sur Mac avec le style macOS : les vrais boutons, à gauche (coins arrondis, fenêtre titrée).
  let nativeButtons = $derived(osDetected === 'macos' && effectiveStyle === 'macos');
  $effect(() => {
    const visible = nativeButtons;
    invoke('set_native_window_buttons', { visible }).catch(() => {});
    // Barre démontée (mini-lecteur) : plus de boutons natifs par-dessus.
    return () => { if (visible) invoke('set_native_window_buttons', { visible: false }).catch(() => {}); };
  });

  // Position résolue : 'right' par défaut, 'left' si explicitement demandé
  let effectivePosition = $derived<'right' | 'left'>(
    $settingsStore.window_controls_position === 'left' ? 'left' : 'right'
  );

  // Suit l'état réel : bouton, Win+↑, double clic ou fenêtre tirée vers le haut.
  $effect(() => {
    const syncState = () => {
      appWindow.isMaximized().then((v) => { isMaximized = v; }).catch(() => {});
      appWindow.isFullscreen().then((v) => { isFullscreen = v; }).catch(() => {});
    };
    syncState();
    let arreter: (() => void) | null = null;
    let fini = false;
    appWindow.onResized(syncState).then((u) => { if (fini) u(); else arreter = u; }).catch(() => {});
    return () => { fini = true; arreter?.(); };
  });

  function minimize() { appWindow.minimize(); }
  function toggleMaximize() { appWindow.toggleMaximize(); }

  // Sur Mac, le vert passe en plein écran comme ailleurs dans le système ; ⌥ + clic agrandit.
  function handleGreenButton(e: MouseEvent) {
    if (osDetected !== 'macos' || e.altKey) toggleMaximize();
    else appWindow.isFullscreen().then((v) => appWindow.setFullscreen(!v)).catch(() => {});
  }

  // Seulement sur le vide : un double clic dans la recherche n'agrandit pas la fenêtre.
  function handleDoubleClick(e: MouseEvent) {
    if ((e.target as HTMLElement).hasAttribute('data-tauri-drag-region')) toggleMaximize();
  }
  function close() {
    if (minimizeToTray) appWindow.hide();
    else appWindow.close();
  }

  // ─── About Sonora popover (wordmark click on Home) + 5-click Easter Egg ───
  let aboutOpen = $state(false);
  let aboutEl = $state<HTMLDivElement | null>(null);
  let logoClicks = 0;
  let logoClickTimer: ReturnType<typeof setTimeout> | undefined;

  function openSocial(url: string) {
    if (typeof window !== "undefined" && "__TAURI_INTERNALS__" in window) {
      openUrl(url).catch(() => window.open(url, "_blank", "noopener,noreferrer"));
    } else {
      window.open(url, "_blank", "noopener,noreferrer");
    }
  }

  function handleWordmarkClick() {
    const onHome = page.url.pathname === "/" && !$nowPlayingOpened;
    if (onHome) {
      aboutOpen = !aboutOpen;
    } else {
      aboutOpen = false;
      closeNowPlaying();
      void goto("/");
    }
    logoClicks += 1;
    clearTimeout(logoClickTimer);
    if (logoClicks >= 5) {
      logoClicks = 0;
      toasts.push({
        type: "success",
        title: "Sonora v1.0.0 — Crafted by @jodrony",
        duration: 3200,
      });
      return;
    }
    logoClickTimer = setTimeout(() => {
      logoClicks = 0;
    }, 2200);
  }

  $effect(() => {
    if (!aboutOpen) return;
    const onPointerDown = (e: MouseEvent) => {
      const target = e.target as Node | null;
      if (aboutEl && target && !aboutEl.contains(target)) {
        aboutOpen = false;
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") aboutOpen = false;
    };
    const timer = setTimeout(() => {
      document.addEventListener("click", onPointerDown);
    }, 20);
    document.addEventListener("keydown", onKeyDown);
    return () => {
      clearTimeout(timer);
      document.removeEventListener("click", onPointerDown);
      document.removeEventListener("keydown", onKeyDown);
    };
  });
</script>

<!-- Bouton mini-lecteur : action de fenêtre (always-on-top compact), donc
     rangé avec les contrôles de fenêtre. Toujours côté "intérieur" du groupe
     (order-first quand les contrôles sont à droite, order-last à gauche)
     pour laisser les 3 contrôles standards contre le coin de la fenêtre. -->
{#snippet trafficLight(fill: string, border: string, glyph: string, label: string, action: (e: MouseEvent) => void, kind: "close" | "minimize" | "fullscreen" | "exit_fullscreen")}
  <button
    type="button"
    class="w-3 h-3 rounded-full flex items-center justify-center cursor-pointer"
    style="background: {fill}; box-shadow: inset 0 0 0 0.5px {border}"
    onclick={action}
    aria-label={label}
    title={label}
  >
    <svg viewBox="0 0 12 12" class="w-3 h-3" style="color: {glyph}" aria-hidden="true">
      {#if kind === "close"}
        <path d="M3.8 3.8l4.4 4.4M8.2 3.8l-4.4 4.4" stroke="currentColor" stroke-width="1.1" stroke-linecap="round" />
      {:else if kind === "minimize"}
        <path d="M3 6h6" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" />
      {:else if kind === "fullscreen"}
        <path d="M3 3h3.6L3 6.6zM9 9H5.4L9 5.4z" fill="currentColor" />
      {:else}
        <path d="M5.5 2.8v2.7H2.8zM6.5 9.2V6.5h2.7z" fill="currentColor" />
      {/if}
    </svg>
  </button>
{/snippet}

{#snippet miniPlayerButton(style: 'macos' | 'windows' | 'linux')}
  <button
    class="cursor-pointer transition-colors
           {style === 'windows'
             ? 'flex items-center justify-center w-11 h-full text-neutral-500 dark:text-neutral-400 hover:bg-neutral-200/60 dark:hover:bg-white/8 hover:text-neutral-700 dark:hover:text-neutral-200'
             : style === 'linux'
               ? 'flex items-center justify-center w-6 h-6 rounded-full bg-neutral-200 dark:bg-white/10 text-neutral-700 dark:text-neutral-300 hover:bg-neutral-300 dark:hover:bg-white/20'
               : 'flex items-center justify-center w-5 h-5 text-neutral-400 dark:text-neutral-500 hover:text-neutral-700 dark:hover:text-neutral-200'}"
    class:order-first={effectivePosition === 'right'}
    class:order-last={effectivePosition === 'left'}
    onclick={() => toggleMiniPlayer()}
    aria-label={$t('mini.enter')}
    title={$t('mini.enter')}
  >
    <Icon icon="lucide:picture-in-picture-2" width={style === 'linux' ? 11 : 13} height={style === 'linux' ? 11 : 13} />
  </button>
{/snippet}

<div
  data-tauri-drag-region
  role="toolbar"
  tabindex="-1"
  class="relative z-30 flex items-center h-15 select-none shrink-0
         bg-(--c-barre) dark:bg-zinc-950/50 backdrop-blur-md
         border-b border-(--c-bord) dark:border-white/6"
  ondblclick={handleDoubleClick}
>
  {#snippet separateur()}
    <span class="w-px h-6 shrink-0 bg-(--c-bord) dark:bg-white/10"></span>
  {/snippet}

  <!-- Marque. `sidebar` pour les couleurs du bouton, pas pour le fond. Le bouton
       de repli suit le logo, presque collé ; caché sur mobile, où le menu s'ouvre autrement. -->
  <div data-tauri-drag-region class="sidebar relative flex items-center gap-1 h-full pr-3 shrink-0 {nativeButtons ? 'pl-[88px]' : 'pl-5'}">
    <span class="flex" data-tauri-drag-region="false">
      <LogoRustMusic
        width={140}
        onWordmarkClick={handleWordmarkClick}
      />
    </span>

    {#if aboutOpen}
      <div
        use:portal
        bind:this={aboutEl}
        role="dialog"
        aria-label="About Sonora"
        class="sonora-about-popover fixed top-[58px] left-5 z-[9998] w-[276px] rounded-[14px] p-3.5 select-none"
      >
        <!-- Top row: emblem + Sonora v1.0.0 + close -->
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2 min-w-0">
            <img
              src="/sonora-logo.png"
              alt=""
              width="20"
              height="20"
              class="w-5 h-5 rounded-full shrink-0 object-cover"
              draggable="false"
            />
            <span class="font-display text-[14.5px] font-semibold tracking-[0.04em] text-[#14161A] dark:text-[#F1F0EC]">
              Sonora
            </span>
            <span class="px-1.5 py-[1px] rounded text-[10px] font-medium tabular-nums bg-black/6 text-[#5B554D] dark:bg-white/8 dark:text-[#C9A779] border border-black/8 dark:border-white/10">
              v1.0.0
            </span>
          </div>
          <button
            type="button"
            onclick={() => (aboutOpen = false)}
            aria-label="Close"
            class="sonora-needle-btn w-6 h-6 rounded-md flex items-center justify-center cursor-pointer text-[#5B554D] dark:text-[#858A94] hover:text-[#14161A] dark:hover:text-[#F1F0EC] hover:bg-black/6 dark:hover:bg-white/8"
          >
            <Icon icon="lucide:x" width={13} />
          </button>
        </div>

        <!-- Author credit -->
        <p class="mt-3 text-[12.5px] text-[#3A3631] dark:text-[#C6CBD4]">
          By
          <button
            type="button"
            onclick={() => openSocial("https://github.com/jodrony/Sonora")}
            class="font-medium text-[#14161A] dark:text-[#F1F0EC] hover:text-[#8F6934] dark:hover:text-[#C9A779] cursor-pointer transition-colors"
          >
            @jodrony
          </button>
        </p>

        <!-- Social & repository icon-badge buttons -->
        <div class="mt-2.5 grid grid-cols-2 gap-1.5">
          <button
            type="button"
            onclick={() => openSocial("https://github.com/jodrony/Sonora")}
            aria-label="GitHub @jodrony/Sonora"
            class="sonora-social-btn inline-flex items-center justify-center gap-1.5 h-8 px-2 rounded-[9px] cursor-pointer text-[11px] font-medium min-w-0"
          >
            <svg viewBox="0 0 24 24" width="13" height="13" fill="currentColor" class="shrink-0" aria-hidden="true">
              <path d="M12 2C6.48 2 2 6.58 2 12.23c0 4.52 2.87 8.35 6.84 9.7.5.1.68-.22.68-.49 0-.24-.01-.88-.01-1.73-2.78.62-3.37-1.37-3.37-1.37-.45-1.18-1.11-1.49-1.11-1.49-.91-.64.07-.63.07-.63 1 .07 1.53 1.06 1.53 1.06.89 1.57 2.34 1.12 2.91.85.09-.66.35-1.12.63-1.38-2.22-.26-4.56-1.14-4.56-5.06 0-1.12.39-2.03 1.03-2.75-.1-.26-.45-1.31.1-2.73 0 0 .84-.27 2.75 1.05A9.34 9.34 0 0 1 12 6.84c.85 0 1.71.12 2.51.35 1.91-1.32 2.75-1.05 2.75-1.05.55 1.42.2 2.47.1 2.73.64.72 1.03 1.63 1.03 2.75 0 3.93-2.34 4.8-4.57 5.05.36.32.68.94.68 1.9 0 1.37-.01 2.48-.01 2.82 0 .27.18.6.69.49A10.22 10.22 0 0 0 22 12.23C22 6.58 17.52 2 12 2Z" />
            </svg>
            <span class="truncate">@jodrony</span>
          </button>

          <button
            type="button"
            onclick={() => openSocial("https://www.instagram.com/theonly_rony/")}
            aria-label="Instagram @theonly_rony"
            class="sonora-social-btn inline-flex items-center justify-center gap-1.5 h-8 px-2 rounded-[9px] cursor-pointer text-[11px] font-medium min-w-0"
          >
            <svg viewBox="0 0 24 24" width="13" height="13" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" class="shrink-0" aria-hidden="true">
              <rect x="2.5" y="2.5" width="19" height="19" rx="5" />
              <circle cx="12" cy="12" r="4" />
              <circle cx="17.5" cy="6.5" r="0.8" fill="currentColor" stroke="none" />
            </svg>
            <span class="truncate">@theonly_rony</span>
          </button>
        </div>

        <!-- Upstream attribution & license -->
        <p class="mt-3 pt-2.5 border-t border-black/8 dark:border-white/8 text-[11px] leading-snug text-[#5B554D] dark:text-[#858A94]">
          Forked from
          <button
            type="button"
            onclick={() => openSocial("https://github.com/larevuegeek/rustmusic-desktop")}
            class="font-medium text-[#3A3631] dark:text-[#C6CBD4] hover:text-[#8F6934] dark:hover:text-[#C9A779] cursor-pointer transition-colors"
          >
            RustMusic
          </button>
          · Licensed under GPL-3.0
        </p>
      </div>
    {/if}
    {#if avecSidebar}
      <span class="hidden md:flex">
        <SidebarButton
          icon={replie ? 'material-symbols:left-panel-open-outline-rounded' : 'material-symbols:left-panel-close-outline-rounded'}
          label={replie ? $t('sidebar.expand') : $t('sidebar.collapse')}
          taille={18}
          onclick={() => settingsStore.set('sidebar_collapsed', replie ? 'false' : 'true')}
        />
      </span>
    {/if}
  </div>

  {#if children}
    {@render separateur()}
    <div data-tauri-drag-region class="flex-1 min-w-0 h-full flex items-center gap-2 md:gap-3 px-3 md:px-4">
      {@render children()}
    </div>
  {:else}
    <div data-tauri-drag-region class="flex-1 h-full"></div>
  {/if}

  {#if effectivePosition === 'right' || nativeButtons}{@render separateur()}{/if}

  <!-- ─── Contrôles : boutons natifs à gauche, seul le mini-lecteur reste ici ─── -->
  {#if nativeButtons}
    <div class="flex items-center px-4 h-full ml-auto">
      {@render miniPlayerButton('macos')}
    </div>

  <!-- ─── Contrôles : style macOS (traffic lights) ─── -->
  {:else if effectiveStyle === 'macos'}
    <div
      class="flex items-center gap-2 px-4 h-full"
      class:ml-auto={effectivePosition === 'right'}
      class:order-first={effectivePosition === 'left'}
    >
      {@render miniPlayerButton('macos')}
      <!-- Ordre et symboles de macOS : rouge, jaune, vert. -->
      <div class="flex items-center gap-2">
        {@render trafficLight("#ff5f57", "#e0443e", "#4d0000", $t("common.close"), close, "close")}
        {@render trafficLight("#febc2e", "#dea123", "#985700", $t("window.minimize"), minimize, "minimize")}
        {@render trafficLight("#28c840", "#1aab29", "#006500",
          osDetected !== 'macos' ? $t("window.maximize") : isFullscreen ? $t("window.exit_fullscreen") : $t("window.fullscreen"),
          handleGreenButton, isFullscreen ? "exit_fullscreen" : "fullscreen")}
      </div>
    </div>

  <!-- ─── Contrôles : style Linux (boutons ronds Adwaita / GNOME) ─── -->
  {:else if effectiveStyle === 'linux'}
    <div
      class="flex items-center gap-1.5 px-3 h-full"
      class:ml-auto={effectivePosition === 'right'}
      class:order-first={effectivePosition === 'left'}
    >
      {@render miniPlayerButton('linux')}
      <!-- Minimize -->
      <button
        class="flex items-center justify-center w-6 h-6 rounded-full cursor-pointer
               bg-neutral-200 dark:bg-white/10
               text-neutral-700 dark:text-neutral-300
               hover:bg-neutral-300 dark:hover:bg-white/20
               transition-colors"
        onclick={minimize}
        aria-label={$t("window.minimize")}
      >
        <svg viewBox="0 0 12 12" width="9" height="9" fill="currentColor">
          <rect x="2" y="5.5" width="8" height="1" />
        </svg>
      </button>

      <!-- Maximize / Restore -->
      <button
        class="flex items-center justify-center w-6 h-6 rounded-full cursor-pointer
               bg-neutral-200 dark:bg-white/10
               text-neutral-700 dark:text-neutral-300
               hover:bg-neutral-300 dark:hover:bg-white/20
               transition-colors"
        onclick={toggleMaximize}
        aria-label={$t("window.maximize")}
      >
        {#if isMaximized}
          <svg viewBox="0 0 12 12" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1.2">
            <rect x="2.5" y="3.5" width="6" height="6" />
            <path d="M4 3.5V2.5h6V8.5H8.5" />
          </svg>
        {:else}
          <svg viewBox="0 0 12 12" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1.2">
            <rect x="2.5" y="2.5" width="7" height="7" />
          </svg>
        {/if}
      </button>

      <!-- Close (rond rouge GNOME) -->
      <button
        class="flex items-center justify-center w-6 h-6 rounded-full cursor-pointer
               bg-neutral-200 dark:bg-white/10
               text-[#5e625d] dark:text-neutral-300
               hover:bg-red-500 hover:text-white
               transition-colors"
        onclick={close}
        aria-label={$t("common.close")}
      >
        <svg viewBox="0 0 12 12" width="9" height="9" fill="none" stroke="currentColor" stroke-width="1.2">
          <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
        </svg>
      </button>
    </div>

  <!-- ─── Contrôles : style Windows (boutons rectangulaires) ─── -->
  {:else}
    <div
      class="flex items-center h-full"
      class:ml-auto={effectivePosition === 'right'}
      class:order-first={effectivePosition === 'left'}
    >
      {@render miniPlayerButton('windows')}
      <!-- Minimize -->
      <button
        class="flex items-center justify-center w-11 h-full cursor-pointer
               text-[#5e625d] dark:text-neutral-300
               hover:bg-[#e5e1d8] dark:hover:bg-white/8
               transition-colors"
        onclick={minimize}
        aria-label={$t("window.minimize")}
      >
        <svg viewBox="0 0 12 12" width="12" height="12" fill="currentColor">
          <rect x="2" y="5.5" width="8" height="1" />
        </svg>
      </button>

      <!-- Maximize / Restore -->
      <button
        class="flex items-center justify-center w-11 h-full cursor-pointer
               text-[#5e625d] dark:text-neutral-300
               hover:bg-[#e5e1d8] dark:hover:bg-white/8
               transition-colors"
        onclick={toggleMaximize}
        aria-label={$t("window.maximize")}
      >
        {#if isMaximized}
          <!-- Restore icon (2 squares) -->
          <svg viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1">
            <rect x="2.5" y="3.5" width="6" height="6" />
            <path d="M4 3.5V2.5h6V8.5H8.5" />
          </svg>
        {:else}
          <!-- Maximize icon (single square) -->
          <svg viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1">
            <rect x="2.5" y="2.5" width="7" height="7" />
          </svg>
        {/if}
      </button>

      <!-- Close (hover rouge spécifique Windows) -->
      <button
        class="flex items-center justify-center w-11 h-full cursor-pointer
               text-[#5e625d] dark:text-neutral-300
               hover:bg-red-500 hover:text-white
               transition-colors"
        onclick={close}
        aria-label={$t("common.close")}
      >
        <svg viewBox="0 0 12 12" width="11" height="11" fill="none" stroke="currentColor" stroke-width="1.1">
          <path d="M2.5 2.5l7 7M9.5 2.5l-7 7" />
        </svg>
      </button>
    </div>
  {/if}

  {#if effectivePosition === 'left'}<span class="order-first flex">{@render separateur()}</span>{/if}
</div>
