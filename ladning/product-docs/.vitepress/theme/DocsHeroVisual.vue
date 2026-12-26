<template>
  <svg class="block-graph" viewBox="0 0 520 340" aria-hidden="true">
    <defs>
      <pattern id="lattice" width="22" height="22" patternUnits="userSpaceOnUse">
        <circle cx="1" cy="1" r="1" fill="currentColor" />
      </pattern>
      <radialGradient id="fade">
        <stop offset="0.5" stop-color="white" />
        <stop offset="1" stop-color="black" />
      </radialGradient>
      <mask id="edges"><rect width="520" height="340" fill="url(#fade)" /></mask>
      <linearGradient id="tile" x2="1" y2="1">
        <stop stop-color="#44e7f1" /><stop offset="1" stop-color="#a6f3a2" />
      </linearGradient>
      <g id="block" stroke="var(--vp-c-bg)" stroke-linejoin="round" stroke-width="1.5">
        <path fill="#147688" d="M0 0v28L-26 14v-28Z"/>
        <path fill="#1aa5a8" d="M0 0v28L26 14v-28Z"/>
        <path fill="url(#tile)" d="M0-28 26-14 0 0-26-14Z"/>
      </g>
    </defs>
    <rect width="520" height="340" mask="url(#edges)" fill="url(#lattice)" opacity=".24" />
    <g fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round">
      <path d="M41 172 148 110 244 56 350 118 466 184 355 248 245 312 148 250 41 172Z" opacity=".4" />
      <path d="M41 172H253L350 118M253 172 355 248M148 110 253 172 148 250" />
      <path d="M148 110H350M148 250H355M253 172H466" stroke-dasharray="4 6" opacity=".6" />
    </g>
    <use href="#block" transform="translate(41 172) scale(.8)"/>
    <use href="#block" transform="translate(148 110)"/>
    <use href="#block" transform="translate(148 250)"/>
    <use href="#block" transform="translate(244 56) scale(.72)"/>
    <use href="#block" transform="translate(245 312) scale(.72)"/>
    <use href="#block" transform="translate(350 118)"/>
    <use href="#block" transform="translate(355 248)"/>
    <use href="#block" transform="translate(466 184) scale(1.18)"/>
    <g transform="translate(250 177)">
      <circle r="71" fill="currentColor" opacity=".09" />
      <circle r="60" fill="var(--vp-c-bg)" stroke="currentColor" opacity=".94" />
      <rect x="-42" y="-42" width="84" height="84" rx="21" fill="#0b1a24"/>
      <g fill="none" stroke="url(#tile)" stroke-width="7" stroke-linecap="round" stroke-linejoin="round">
        <circle cx="-8" cy="-9" r="16"/>
        <path d="M4 3 24 23l-7 7M16 15l-7 7"/>
      </g>
      <circle cx="-8" cy="-9" r="4" fill="#b9f592" />
    </g>
  </svg>
</template>

<style scoped>
.block-graph {
  color: var(--vp-c-brand-1);
  display: block;
  width: 100%;
  max-width: 500px;
  margin-left: auto;
}
</style>
