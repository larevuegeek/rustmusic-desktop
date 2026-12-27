<script lang="ts">
  let {
    onWordmarkClick,
  }: {
    width?: number;
    onWordmarkClick?: (e: MouseEvent) => void;
    onBetaClick?: (e: MouseEvent) => void;
  } = $props();
</script>

<div class="inline-flex items-center shrink-0 select-none">
  <button
    type="button"
    class="sonora-brand-btn inline-flex items-center gap-2 cursor-pointer rounded-md focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-[#C9A779]/60"
    onclick={(e) => {
      if (!onWordmarkClick) return;
      e.stopPropagation();
      onWordmarkClick(e);
    }}
    title="Sonora"
    aria-label="Sonora"
  >
    <img
      src="/sonora-logo.png"
      alt=""
      width="26"
      height="26"
      class="sonora-logo-emblem w-[26px] h-[26px] rounded-full shrink-0 object-cover"
      draggable="false"
    />
    <span class="font-display text-[17.5px] font-semibold tracking-[0.04em] leading-none">
      <span class="text-[#14161A] dark:text-[#F1F0EC]">Son</span><span class="text-[#8F6934] dark:text-[#C9A779]">ora</span>
    </span>
  </button>
</div>
