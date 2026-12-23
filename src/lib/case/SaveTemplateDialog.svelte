<!--
  存為範本（畫布 A119）：把正在撰寫的內容存成可用於所有個案的範本。
  內容可先修改；含有這位個案的姓名或個案代號時提醒，但不阻擋儲存。
-->
<script lang="ts">
  import { untrack } from 'svelte';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import TextField from '#lib/ui/TextField.svelte';
  import {
    addTemplate,
    isNameError,
    mentionsClient,
    TEMPLATE_NAME_MAX,
    type RecordTemplate
  } from './recordTemplates.ts';

  type Props = {
    /** 正在撰寫的內容 */
    notes: string;
    psychologistNotes: string;
    client: { name: string; client_id: string | null };
    onsaved: (template: RecordTemplate) => void;
    onclose: () => void;
  };
  let { notes, psychologistNotes, client, onsaved, onclose }: Props = $props();

  const uid = $props.id();
  let open = $state(true);
  let name = $state('');
  let text = $state(untrack(() => ({ notes, psychologist: psychologistNotes })));
  let mentions = $derived({
    notes: mentionsClient(text.notes, client),
    psychologist: mentionsClient(text.psychologist, client)
  });
  let nameError = $state('');
  let failed = $state('');
  let saving = $state(false);

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (saving) return;
    saving = true;
    nameError = failed = '';
    try {
      const template = await addTemplate({
        name,
        notes: text.notes,
        psychologist_notes: text.psychologist
      });
      open = false;
      onsaved(template);
    } catch (error) {
      console.error('儲存紀錄範本失敗:', error);
      if (isNameError(error)) nameError = errorText(error);
      else failed = errorText(error);
    } finally {
      saving = false;
    }
  }

  function cancel() {
    open = false;
    onclose();
  }
</script>

{#snippet field(id: 'notes' | 'psychologist', label: string, placeholder: string)}
  <div class="tn-field">
    <label for="template-{id}-{uid}">{label}</label>
    <textarea
      id="template-{id}-{uid}"
      class="tn-input {id}"
      {placeholder}
      aria-describedby={mentions[id] ? `template-${id}-mention-${uid}` : undefined}
      bind:value={text[id]}></textarea>
    <span class="tn-hint" id="template-{id}-mention-{uid}" role="status">
      {#if mentions[id]}{t('templates.save.mention')}{/if}
    </span>
  </div>
{/snippet}

<Dialog bind:open title={t('templates.save.title')} width={520} closeOnBackdrop={false} {onclose}>
  <form id="save-template-{uid}" onsubmit={save}>
    <span class="cp-cap">{t('templates.save.hint')}</span>
    {#if failed}
      <Alert tone="danger" title={t('templates.saveFailed')}>{failed}</Alert>
    {/if}
    <TextField
      label={t('templates.name')}
      placeholder={t('templates.name.placeholder')}
      maxlength={TEMPLATE_NAME_MAX}
      bind:value={name}
      error={nameError}
    />
    {@render field('notes', t('record.notes'), t('templates.notes.placeholder'))}
    {@render field(
      'psychologist',
      t('record.psychologist'),
      t('templates.psychologist.placeholder')
    )}
  </form>
  {#snippet actions()}
    <Button onclick={cancel} disabled={saving}>{t('common.cancel')}</Button>
    <Button variant="primary" type="submit" form="save-template-{uid}" disabled={saving}>
      {t('templates.save.action')}
    </Button>
  {/snippet}
</Dialog>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  form :global(.tn-field) {
    width: auto;
  }
  label {
    font-size: 14px;
    font-weight: 500;
  }
  textarea {
    resize: vertical;
    font-family: inherit;
    line-height: 1.7;
  }
  .notes {
    min-height: 170px;
  }
  .psychologist {
    min-height: 90px;
  }
  .tn-field > .tn-hint {
    font-size: 13px;
    font-weight: 400;
  }
  .tn-hint:empty {
    display: none;
  }
</style>
