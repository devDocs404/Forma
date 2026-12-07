<script lang="ts">
  import { getCurrency, setCurrency } from "../lib/format";

  let currency = $state(getCurrency());
  $effect(() => setCurrency(currency));
</script>

<div class="page">
  <h1>Settings</h1>
  <div class="card form">
    <label>Currency symbol <input bind:value={currency} maxlength="4" /></label>
  </div>
  <div class="card">
    <h3>Keyboard shortcuts</h3>
    <div class="kv">
      <span>Ctrl + N</span><span>New project (Projects page)</span>
      <span>Ctrl + O</span><span>Import files (inside a project)</span>
      <span>Ctrl + F</span><span>Search files</span>
      <span>Ctrl + A</span><span>Select all files</span>
      <span>Delete</span><span>Remove selected files from project (files on disk are kept)</span>
      <span>F5</span><span>Re-check files: missing / modified → re-analyse</span>
      <span>Escape</span><span>Clear selection</span>
    </div>
  </div>
  <p class="note">
    Data is stored locally in %APPDATA%\dev.forma.desktop (database, backup and geometry cache). No account or
    network connection is needed.
  </p>
</div>

<style>
  .page {
    padding: 20px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 640px;
  }
  .form label {
    display: grid;
    grid-template-columns: 160px 100px;
    align-items: center;
    color: var(--muted);
  }
  .kv {
    margin-top: 8px;
  }
  .kv > :nth-child(even) {
    text-align: left;
  }
</style>
