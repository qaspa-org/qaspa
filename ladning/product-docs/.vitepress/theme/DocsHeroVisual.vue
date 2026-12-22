<script setup lang="ts">
import { withBase } from "vitepress";
</script>

<template>
  <div class="qaspa-hero-visual">
    <img :src="withBase('/quantum-guard.webp')" alt="" />
  </div>
</template>

<style scoped>
.qaspa-hero-visual { width: min(350px, 34vw); margin: auto 0 auto auto; opacity: 0.76; }
.qaspa-hero-visual img { width: 100%; border-radius: 28px; box-shadow: 0 0 70px #00d4e633; }
@media (max-width: 900px) { .qaspa-hero-visual { display: none; } }
</style>
