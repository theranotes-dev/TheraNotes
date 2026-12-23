<!--
  移動重複的行程時，詢問只改這一次還是全部（畫布 A114）。預設僅這一次，影響較小。
-->
<script lang="ts">
  import { t } from '#lib/i18n/index.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import '#lib/case/case.css';

  export type Scope = 'once' | 'all';
  type Props = {
    title: string;
    rule: 'weekly' | 'monthly';
    /** 原本與新的時間，已寫成文字 */
    from: string;
    to: string;
    onapply: (scope: Scope) => void;
    oncancel: () => void;
  };
  let { title, rule, from, to, onapply, oncancel }: Props = $props();

  const uid = $props.id();
  let open = $state(true);
  let scope = $state<Scope>('once');

  function submit(event: SubmitEvent) {
    event.preventDefault();
    open = false;
    onapply(scope);
  }
  function cancel() {
    open = false;
    oncancel();
  }
</script>

{#snippet choice(value: Scope)}
  <label class="tn-check">
    <input type="radio" name="scope-{uid}" {value} bind:group={scope} />
    <span class="cp-col">
      {t(`calendar.scope.${value}`)}
      <span class="cp-cap">{t(`calendar.scope.${value}.${rule}`)}</span>
    </span>
  </label>
{/snippet}

<Dialog bind:open title={t('calendar.scope.title', { title })} width={420} onclose={oncancel}>
  <form id="scope-{uid}" onsubmit={submit}>
    <span class="cp-cap">{t(`calendar.scope.${rule}`, { from, to })}</span>
    {@render choice('once')}
    {@render choice('all')}
  </form>
  {#snippet actions()}
    <Button onclick={cancel}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="scope-{uid}">{t('calendar.scope.apply')}</Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .tn-check {
    align-items: flex-start;
  }
  input {
    border-radius: 50%;
    margin-top: 3px;
  }
</style>
