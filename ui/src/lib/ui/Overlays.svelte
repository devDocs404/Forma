<!-- Toasts and the confirm/prompt dialog host. Mounted once in App. -->
<script lang="ts">
  import { dialogs, toasts } from "../stores.svelte";
  import Icon from "./Icon.svelte";

  let input = $state<HTMLInputElement>();
  let value = $state("");

  $effect(() => {
    const d = dialogs.current;
    if (d?.kind === "prompt") {
      value = d.value;
      queueMicrotask(() => input?.select());
    }
  });

  function close(ok: boolean) {
    const d = dialogs.current;
    if (!d) return;
    dialogs.current = null;
    if (d.kind === "confirm") d.resolve(ok);
    else d.resolve(ok && value.trim() ? value.trim() : null);
  }

  function onKey(e: KeyboardEvent) {
    if (!dialogs.current) return;
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      close(false);
    } else if (e.key === "Enter") {
      e.preventDefault();
      close(true);
    }
  }
</script>

<svelte:window onkeydowncapture={onKey} />

{#if dialogs.current}
  {@const d = dialogs.current}
  <div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && close(false)}>
    <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="dlg-title">
      <h2 id="dlg-title">{d.title}</h2>
      {#if d.message}<p>{d.message}</p>{/if}
      {#if d.kind === "prompt"}
        <input bind:this={input} bind:value placeholder={d.placeholder} />
      {/if}
      <div class="actions">
        <button onclick={() => close(false)}>Cancel <kbd>Esc</kbd></button>
        <button
          class={d.danger ? "danger-solid" : "primary"}
          disabled={d.kind === "prompt" && !value.trim()}
          onclick={() => close(true)}>{d.confirmLabel ?? "OK"} <kbd>↵</kbd></button
        >
      </div>
    </div>
  </div>
{/if}

<div class="toasts" aria-live="polite">
  {#each toasts.list as t (t.id)}
    <div class="toast {t.kind}">
      <Icon name={t.kind === "error" ? "alert" : "check"} size={14} />
      <span>{t.text}</span>
    </div>
  {/each}
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 0.6);
    display: grid;
    place-items: start center;
    padding-top: 18vh;
    z-index: 100;
    animation: fade 0.12s ease-out;
  }
  .dialog {
    width: min(420px, 92vw);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px;
    display: grid;
    gap: 12px;
    box-shadow: 0 16px 48px rgb(0 0 0 / 0.5);
    animation: pop 0.14s ease-out;
  }
  h2 {
    font-size: 16px;
  }
  p {
    margin: 0;
    color: var(--body);
    line-height: 1.5;
  }
  input {
    width: 100%;
    height: 36px;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 4px;
  }
  kbd {
    margin-left: 4px;
    opacity: 0.6;
  }
  .toasts {
    position: fixed;
    right: 16px;
    bottom: 16px;
    display: grid;
    gap: 8px;
    z-index: 110;
  }
  .toast {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 14px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    border-radius: 8px;
    max-width: 380px;
    box-shadow: 0 8px 24px rgb(0 0 0 / 0.4);
    animation: slide 0.18s ease-out;
  }
  .toast.ok :global(svg) {
    color: var(--ok);
  }
  .toast.error {
    border-color: color-mix(in srgb, var(--danger) 50%, var(--border));
  }
  .toast.error :global(svg) {
    color: var(--danger);
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  @keyframes pop {
    from {
      opacity: 0;
      transform: translateY(-6px) scale(0.98);
    }
  }
  @keyframes slide {
    from {
      opacity: 0;
      transform: translateY(8px);
    }
  }
</style>
