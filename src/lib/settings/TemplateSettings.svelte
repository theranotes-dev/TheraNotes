<!--
  設定「紀錄範本」（畫布 A116、A120）：建立、修改與刪除範本，以及新增紀錄時使用哪一份。
  修改在停止輸入後自動儲存；名稱還不能用時（空白或重複）先沿用原本的名稱，內容照樣儲存。
-->
<script lang="ts">
  import { onDestroy, onMount, tick } from 'svelte';
  import {
    addTemplate,
    deleteTemplate,
    isNameError,
    listTemplates,
    restoreTemplate,
    setDefaultTemplate,
    TEMPLATE_NAME_MAX,
    unusedName,
    updateTemplate,
    type DeletedTemplate,
    type RecordTemplate,
    type TemplateText
  } from '#lib/case/recordTemplates.ts';
  import '#lib/case/case.css';
  import { trackUnwritten } from '#lib/drafts.ts';
  import { errorText } from '#lib/errors.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import Alert from '#lib/ui/Alert.svelte';
  import Button from '#lib/ui/Button.svelte';
  import Loader from '#lib/ui/Loader.svelte';
  import TextField from '#lib/ui/TextField.svelte';
  import { showProblem, showToast } from '#lib/ui/toast.svelte.ts';
  import SettingRow from './SettingRow.svelte';

  const SAVE_DELAY_MS = 500;
  const uid = $props.id();

  let templates = $state<RecordTemplate[] | null>(null);
  let defaultId = $state<number | null>(null);
  let selectedId = $state<number | null>(null);
  /** 右邊正在編輯的文字，存好後才寫回 templates */
  let edit = $state<TemplateText>({ name: '', notes: '', psychologist_notes: '' });
  let nameError = $state('');
  let failed = $state('');
  let loadFailed = $state('');
  let nameInput = $state<HTMLElement>();
  let selected = $derived(templates?.find(({ id }) => id === selectedId) ?? null);

  async function load(select: number | null = null) {
    try {
      const loaded = await listTemplates();
      templates = loaded.templates;
      defaultId = loaded.default_id;
      show(templates.find(({ id }) => id === select) ?? templates[0] ?? null);
    } catch (error) {
      console.error('讀取紀錄範本失敗:', error);
      loadFailed = errorText(error);
    }
  }
  onMount(() => void load());

  function show(template: RecordTemplate | null) {
    selectedId = template?.id ?? null;
    edit = {
      name: template?.name ?? '',
      notes: template?.notes ?? '',
      psychologist_notes: template?.psychologist_notes ?? ''
    };
    nameError = '';
  }

  // ── 自動儲存 ────────────────────────────────
  let timer: ReturnType<typeof setTimeout> | undefined;
  let pending = false;
  /** 依序寫入；結果是最後一次有沒有成功 */
  let queue: Promise<boolean> = Promise.resolve(true);
  const untrack = trackUnwritten({ flush });
  onDestroy(() => {
    void flush().then((saved) => {
      untrack();
      tellNameKept();
      if (!saved) showProblem(t('templates.saveFailed'), failed, 'templates.saveFailed');
    });
  });

  function changed() {
    pending = true;
    clearTimeout(timer);
    timer = setTimeout(() => void flush(), SAVE_DELAY_MS);
  }

  /** 立刻寫入還沒存的修改。回傳 false 表示寫不進去 */
  function flush(): Promise<boolean> {
    clearTimeout(timer);
    if (!pending || !selected) return queue;
    pending = false;
    const id = selected.id;
    const text = { ...edit };
    queue = queue.then(() => write(id, text));
    return queue;
  }

  async function write(id: number, text: TemplateText): Promise<boolean> {
    try {
      let saved: RecordTemplate;
      let refused = '';
      try {
        saved = await updateTemplate(id, text);
      } catch (error) {
        if (!isNameError(error)) throw error;
        refused = errorText(error);
        const name = templates?.find((template) => template.id === id)?.name ?? '';
        saved = await updateTemplate(id, { ...text, name });
      }
      templates = (templates ?? []).map((template) => (template.id === id ? saved : template));
      if (selectedId === id) nameError = refused;
      failed = '';
      return true;
    } catch (error) {
      console.error('儲存紀錄範本失敗:', error);
      failed = errorText(error);
      // 內容還在畫面上，下次輸入或離開時再試
      if (selectedId === id) pending = true;
      return false;
    }
  }

  /** 改到一半的名稱不能用（空白或重複）就離開這一份時，說明名稱沒有變 */
  function tellNameKept() {
    if (nameError && selected) showToast(t('templates.nameKept', { name: selected.name }));
  }

  // ── 新增、切換與刪除 ─────────────────────────
  async function choose(template: RecordTemplate) {
    if (template.id === selectedId || !(await flush())) return;
    tellNameKept();
    show(templates?.find(({ id }) => id === template.id) ?? null);
  }

  async function add() {
    if (!(await flush())) return;
    tellNameKept();
    failed = '';
    try {
      const name = unusedName(t('templates.newName'), templates ?? []);
      const added = await addTemplate({ name, notes: '', psychologist_notes: '' });
      templates = [...(templates ?? []), added];
      show(added);
      await tick();
      const input = nameInput?.querySelector('input');
      input?.focus();
      input?.select();
    } catch (error) {
      console.error('新增紀錄範本失敗:', error);
      failed = errorText(error);
    }
  }

  async function remove() {
    if (!selected || !templates || !(await flush())) return;
    const index = templates.findIndex(({ id }) => id === selectedId);
    failed = '';
    try {
      const deleted = await deleteTemplate(templates[index].id);
      templates = templates.filter(({ id }) => id !== deleted.template.id);
      if (deleted.was_default) defaultId = null;
      show(templates[index] ?? templates[index - 1] ?? null);
      showToast(t('templates.deleted', { name: deleted.template.name }), {
        action: { label: t('common.undo'), run: () => undoRemove(deleted) }
      });
    } catch (error) {
      console.error('刪除紀錄範本失敗:', error);
      failed = errorText(error);
    }
  }

  async function undoRemove(deleted: DeletedTemplate) {
    const saved = await flush();
    try {
      await restoreTemplate(deleted);
      // 目前這一份還存不進去時留在原處，畫面上的文字才不會被蓋掉
      if (saved) await load(deleted.template.id);
      else templates = (await listTemplates()).templates;
    } catch (error) {
      console.error('復原紀錄範本失敗:', error);
      showProblem(t('templates.restoreFailed'), errorText(error));
    }
  }

  async function chooseDefault(select: HTMLSelectElement) {
    const before = defaultId;
    failed = '';
    try {
      defaultId = select.value ? Number(select.value) : null;
      await setDefaultTemplate(defaultId);
    } catch (error) {
      console.error('儲存預設範本失敗:', error);
      defaultId = before;
      select.value = before === null ? '' : String(before);
      failed = errorText(error);
    }
  }
</script>

{#snippet plus()}
  <svg class="cp-i" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
{/snippet}

<div class="cp-col page">
  {#if loadFailed}
    <Alert tone="danger" title={t('templates.loadFailed')}>{loadFailed}</Alert>
  {:else if !templates}
    <div class="waiting"><Loader label={t('templates.loading')} /></div>
  {:else}
    {#if failed}
      <Alert tone="danger" title={t('templates.saveFailed')} onclose={() => (failed = '')}>
        {failed}
      </Alert>
    {/if}
    <section class="cp-pane start" aria-label={t('settings.section.templates')}>
      <SettingRow
        label={t('templates.default')}
        hint={t('templates.default.hint')}
        labelFor="templates-default-{uid}"
      >
        <select
          id="templates-default-{uid}"
          class="tn-input default"
          value={defaultId === null ? '' : String(defaultId)}
          onchange={(event) => void chooseDefault(event.currentTarget)}
        >
          <option value="">{t('templates.blank')}</option>
          {#each templates as template (template.id)}
            <option value={String(template.id)}>{template.name}</option>
          {/each}
        </select>
      </SettingRow>
    </section>

    {#if !selected}
      <section class="cp-pane empty">
        <h2>{t('templates.empty.title')}</h2>
        <span class="cp-cap">{t('templates.empty.body')}</span>
        <Button variant="primary" onclick={() => void add()}>
          {@render plus()}{t('templates.add')}
        </Button>
      </section>
    {:else}
      <section class="cp-pane editor">
        <div class="cp-col mine">
          <h2 id="templates-mine-{uid}">{t('templates.mine')}</h2>
          <ul aria-labelledby="templates-mine-{uid}">
            {#each templates as template (template.id)}
              <li>
                <button
                  type="button"
                  class="item"
                  aria-current={template.id === selectedId ? 'true' : undefined}
                  onclick={() => void choose(template)}
                >
                  {template.name}
                </button>
              </li>
            {/each}
          </ul>
          <button type="button" class="tn-nav add" onclick={() => void add()}>
            {@render plus()}{t('templates.add')}
          </button>
        </div>
        <div class="cp-col fields" oninput={changed} onfocusout={() => void flush()}>
          <div bind:this={nameInput}>
            <TextField
              label={t('templates.name')}
              placeholder={t('templates.name.placeholder')}
              maxlength={TEMPLATE_NAME_MAX}
              bind:value={edit.name}
              error={nameError}
            />
          </div>
          <label class="tn-field">
            <span>{t('record.notes')}</span>
            <textarea
              class="tn-input notes"
              placeholder={t('templates.notes.placeholder')}
              bind:value={edit.notes}></textarea>
          </label>
          <label class="tn-field">
            <span>{t('record.psychologist')}</span>
            <textarea
              class="tn-input psychologist"
              placeholder={t('templates.psychologist.placeholder')}
              bind:value={edit.psychologist_notes}></textarea>
          </label>
          <div class="cp-row">
            <span class="cp-cap">{t('templates.note')}</span>
            <span class="cp-sp"></span>
            <Button variant="ghost" onclick={() => void remove()}>{t('templates.delete')}</Button>
          </div>
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .page {
    gap: 16px;
  }
  .waiting {
    display: grid;
    place-content: center;
    min-height: 240px;
  }
  .start {
    padding: 18px 22px;
  }
  .default {
    width: 220px;
  }
  h2 {
    margin: 0;
    font: var(--text-h3);
    font-size: 16px;
  }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    padding: 40px 22px;
    text-align: center;
  }
  .empty :global(.tn-btn) {
    margin-top: 6px;
  }
  .editor {
    display: flex;
    flex-wrap: wrap;
    align-items: stretch;
  }
  .mine {
    flex: 1 0 200px;
    max-width: 100%;
    padding: 14px 12px;
    gap: 2px;
  }
  .mine h2 {
    padding: 4px 12px 8px;
  }
  .mine ul {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .item {
    width: 100%;
    padding: 9px 12px;
    border: 0;
    border-radius: var(--radius-md);
    background: transparent;
    font: inherit;
    font-size: 14px;
    color: inherit;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .item:hover {
    background: var(--surface-hover);
  }
  .item[aria-current='true'] {
    background: var(--brand-soft);
  }
  .add {
    margin-top: 4px;
    color: var(--ink-muted);
  }
  /* 放得下時與左邊並排，中間一條線；放不下就排到下方，線改在上緣 */
  .fields {
    flex: 999 1 360px;
    padding: 18px 22px;
    gap: 14px;
    box-shadow: -1px -1px 0 var(--line);
  }
  .fields :global(.tn-field) {
    width: auto;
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
    min-height: 120px;
  }
</style>
