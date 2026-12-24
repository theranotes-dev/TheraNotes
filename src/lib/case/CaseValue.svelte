<!--
  個案頁的一項資料（畫布 A150 至 A154）：平常顯示內容，點一下就在原處修改。
  文字與日期在原處變成輸入框，選項開啟選單，固定時段開啟小視窗。
  按 Enter 或點選別處儲存，Tab 儲存並移到下一項，Esc 取消；存不了時留在修改狀態並說明。
  沒有給 editing 時只能看。敏感欄位預設遮住，按「顯示」才看得到。
-->
<script lang="ts">
  import './case.css';
  import { open as pickFiles } from '@tauri-apps/plugin-dialog';
  import { onDestroy, tick, untrack } from 'svelte';
  import { trackUnwritten } from '#lib/drafts.ts';
  import { formatYmd } from '#lib/i18n/format.ts';
  import { t } from '#lib/i18n/index.svelte.ts';
  import type { Case } from '#lib/types.ts';
  import Button from '#lib/ui/Button.svelte';
  import DateField from '#lib/ui/DateField.svelte';
  import { firstInvalidDate } from '#lib/ui/dateGrid.ts';
  import Loader from '#lib/ui/Loader.svelte';
  import { isMenuOpen, toggleMenu, type MenuEntry } from '#lib/ui/menu.svelte.ts';
  import { dismissProblem, showProblem } from '#lib/ui/toast.svelte.ts';
  import { showUndoable } from '#lib/ui/undo.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';
  import {
    addAttachment,
    attachmentErrorText,
    fromPath,
    UPLOAD_EXTENSIONS
  } from './attachments.ts';
  import { statusEntries } from './caseActions.svelte.ts';
  import {
    choicesOf,
    editKindOf,
    fullLabel,
    isTyped,
    missingText,
    saveErrorText,
    tidy,
    type CaseEditing
  } from './caseEdit.svelte.ts';
  import {
    fieldText,
    fileName,
    hasValue,
    isMasked,
    maskValue,
    tagsOf,
    type FieldName
  } from './caseView.ts';
  import RecordTags from './RecordTags.svelte';
  import ScheduleEditor from './ScheduleEditor.svelte';

  type Props = {
    item: Case;
    field: FieldName;
    editing?: CaseEditing;
    /** 整段文字（個案概念化、病史），不是「名稱、內容」的一列 */
    prose?: boolean;
    /** 放在標題裡：字型與外層相同，也不念欄位名稱 */
    heading?: boolean;
    /** 危機程度以標籤顯示 */
    tagged?: boolean;
    /** 個案標籤一個一個顯示（摘要），不是一行文字 */
    chips?: boolean;
    /** 固定時段的小視窗要不要有「晤談時間不固定」 */
    flexible?: boolean;
    onopenfile?: (reference: string) => void;
  };
  let {
    item,
    field,
    editing,
    prose = false,
    heading = false,
    tagged = false,
    chips = false,
    flexible = true,
    onopenfile
  }: Props = $props();

  const kind = $derived(editing ? editKindOf(field) : null);
  const label = $derived(fullLabel(field));
  const filled = $derived(field === 'leave_count' || hasValue(item, field));
  const masked = $derived(isMasked(field) && filled);
  const mono = $derived(masked && field !== 'email' && field !== 'address');
  /** 按過「顯示」 */
  let revealed = $state(false);

  const shown = $derived.by(() => {
    if (field === 'leave_count') return t('case.value.times', { count: item.leave_count ?? 0 });
    const text = fieldText(item, field);
    if (field === 'family_genogram') return fileName(text);
    return masked && !revealed ? maskValue(field, text) : text;
  });

  let trigger = $state<HTMLElement>();
  let root = $state<HTMLElement>();
  let area = $state<HTMLTextAreaElement>();
  let tagInput = $state<RecordTags>();
  let active = $state(false);
  let text = $state('');
  let error = $state('');
  /** 內容不對（例如個案代號重複），不是寫入失敗 */
  let refused = false;
  let committing: Promise<boolean> | null = null;
  let scheduling = $state(false);
  let scheduleEditor = $state<ScheduleEditor>();
  let addingFile = $state(false);
  let destroyed = false;

  const uid = $props.id();
  const opened = $derived(scheduling || isMenuOpen(trigger));
  const stored = () => (field === 'schedule' ? '' : String(item[field] ?? ''));
  const changed = () => tidy(kind, text) !== tidy(kind, stored());

  async function start(value = stored(), caret = value.length) {
    if (active || !editing) return;
    text = value;
    error = '';
    active = true;
    await tick();
    const input = root?.querySelector<HTMLInputElement | HTMLTextAreaElement>('input, textarea');
    input?.focus();
    input?.setSelectionRange(caret, caret);
  }

  /** 收起輸入框，回到顯示的樣子 */
  function close() {
    active = false;
    error = '';
    if (kind === 'long') editing?.dropDraft(field);
  }

  /** 存入修改的內容。回傳 false 表示存不了，留在修改狀態 */
  function commit(): Promise<boolean> {
    if (!active) return Promise.resolve(true);
    committing ??= write().finally(() => (committing = null));
    return committing;
  }

  async function write(): Promise<boolean> {
    refused = true;
    // 還在這一頁時，無法辨識的日期由日期欄位自己說明
    if (kind === 'date' && firstInvalidDate(root)) {
      return fail(t('dateField.invalid', { example: formatYmd(new Date()) }));
    }
    tagInput?.commit();
    const typed = text;
    const value = tidy(kind, typed);
    if (!changed()) {
      close();
      return true;
    }
    error = missingText(field, value);
    if (error) return fail(error);
    try {
      await editing?.save({ [field]: value || null }, label);
      if (text !== typed) {
        // 儲存的期間又打了字：留在修改狀態，之後再存一次；已經離開就立即存
        if (destroyed) return await write();
        refused = false;
        return false;
      }
      close();
      return true;
    } catch (reason) {
      const code = String(reason);
      refused = code.startsWith('CASE_CLIENT_ID') || code.startsWith('CASE_NAME');
      if (!refused) console.error('儲存個案資料失敗:', reason);
      error = saveErrorText(reason);
      return fail(error);
    }
  }

  function fail(reason: string): false {
    // 已經離開這一頁，輸入框不在了，改用訊息說明
    if (destroyed) showProblem(t('case.fieldFailed', { label }), reason);
    return false;
  }

  /** 關閉程式前存入。不能存的內容（例如空白的姓名）不擋下關閉 */
  async function flush(): Promise<boolean> {
    if ((await commit()) || refused) return true;
    // 沒有錯誤卻沒存完：儲存的期間又打了字
    return !error && ((await commit()) || refused);
  }

  async function backToValue() {
    await tick();
    trigger?.focus();
  }

  /** 儲存並回到顯示的樣子。存不了時留在輸入框 */
  async function finish() {
    if (await commit()) await backToValue();
  }

  function cancel() {
    const typed = text;
    const lost = kind === 'long' && changed();
    close();
    void backToValue();
    if (lost) {
      const undo = () => {
        void editing?.reopen(field, typed);
        return false;
      };
      showUndoable(t('case.editCancelled'), undo, item.id);
    }
  }

  // 從「復原」或「繼續編輯」回來，接著改上次的內容
  $effect(() => {
    const resuming = editing?.resuming;
    if (resuming?.field !== field) return;
    untrack(() => {
      if (editing) editing.resuming = null;
      if (active) {
        // 按「復原」之前又點了這一欄：換回上次的內容，也不當成點選別處而存入
        clearTimeout(leavingTimer);
        text = resuming.value;
        area?.focus();
      } else void start(resuming.value).then(() => root?.scrollIntoView({ block: 'nearest' }));
      editing?.keepDraft(field, resuming.value);
    });
  });

  $effect(() => {
    if (!active) return;
    return trackUnwritten({ flush });
  });

  onDestroy(() => {
    destroyed = true;
    // 換頁或切換分頁也是「點選別處」
    void commit();
  });

  // 點選別處時儲存。等這一下點擊結束才收起輸入框，否則版面移動後會點不到原本要點的地方
  let leaving = false;
  let leavingTimer: ReturnType<typeof setTimeout> | undefined;
  $effect(() => {
    if (!active) return;
    leaving = false;
    const down = (event: PointerEvent) => {
      leaving = !(event.target instanceof Node && root?.contains(event.target));
    };
    const up = () => {
      if (leaving) {
        // 打到一半的標籤先加進來：這一下點擊若切換分頁，之後就讀不到了
        tagInput?.commit();
        leavingTimer = setTimeout(() => void commit());
      }
      leaving = false;
    };
    const onSave = () => void finish();
    document.addEventListener('pointerdown', down, true);
    document.addEventListener('pointerup', up, true);
    // Ctrl S
    window.addEventListener('app-save-trigger', onSave);
    return () => {
      document.removeEventListener('pointerdown', down, true);
      document.removeEventListener('pointerup', up, true);
      window.removeEventListener('app-save-trigger', onSave);
    };
  });

  /** 焦點由鍵盤或程式移到別處（例如 Ctrl F 開啟搜尋）。切換到其他程式時不算 */
  function onfocusout(event: FocusEvent) {
    const next = event.relatedTarget;
    if (leaving || !(next instanceof Node) || root?.contains(next)) return;
    void commit();
  }

  async function onEditorKey(event: KeyboardEvent) {
    // 正在選字（注音、拼音）時按的 Enter 與 Esc 屬於輸入法
    if (event.defaultPrevented || isInputMethodKey(event)) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      cancel();
      return;
    }
    const target = event.target;
    if (!(target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)) return;
    if (event.key === 'Tab') {
      event.preventDefault();
      if (await commit()) await moveOn(event.shiftKey ? -1 : 1);
    } else if (event.key === 'Enter' && kind !== 'long') {
      event.preventDefault();
      await finish();
    }
  }

  /** 移到下一項（或上一項）；是打字的欄位就直接開始修改 */
  async function moveOn(step: 1 | -1) {
    await tick();
    const all = [...document.querySelectorAll<HTMLElement>('main [data-editable]')];
    const next = trigger ? all[all.indexOf(trigger) + step] : undefined;
    (next ?? trigger)?.focus();
    if (next?.dataset.editable === 'typed') next.click();
  }

  // 長篇文字的高度跟著內容，太長時在框內捲動
  $effect(() => {
    void text;
    if (!area) return;
    area.style.height = 'auto';
    area.style.height = `${Math.min(Math.max(area.scrollHeight + 2, 96), 420)}px`;
  });

  /** 點在文字的哪個位置，游標就放在那裡 */
  function clickedOffset(event: MouseEvent): number | undefined {
    if (event.detail === 0 || typeof document.caretRangeFromPoint !== 'function') return;
    const range = document.caretRangeFromPoint(event.clientX, event.clientY);
    const matches = range?.startContainer.nodeType === 3 && trigger?.contains(range.startContainer);
    return matches && range.startContainer.textContent === stored() ? range.startOffset : undefined;
  }

  function onclick(event: MouseEvent) {
    // 拖曳選取文字（要複製）時不進入修改
    const selection = window.getSelection();
    if (selection && !selection.isCollapsed && trigger?.contains(selection.anchorNode)) return;
    activate(clickedOffset(event));
  }

  function onTriggerKey(event: KeyboardEvent) {
    if (event.key !== 'Enter' && event.key !== ' ') return;
    event.preventDefault();
    activate();
  }

  function activate(caret?: number) {
    if (isTyped(kind)) {
      const waiting = editing?.unfinished;
      // 這一欄上次有沒寫完的內容時，從那裡接著改
      if (waiting?.field === field) editing?.resume(field, waiting.value);
      else void start(undefined, caret);
    } else if (kind === 'schedule') {
      if (scheduling) scheduleEditor?.dismiss();
      else scheduling = true;
    } else if (kind === 'file' && !filled) void chooseFile();
    else openMenu();
  }

  function menuItems(): MenuEntry[] {
    if (kind === 'status') return statusEntries(item);
    if (kind === 'file') {
      return [
        { label: t('files.field.replace'), run: () => chooseFile() },
        { label: t('files.field.remove'), run: () => saveNow(null) }
      ];
    }
    return choicesOf(item, field).map((choice) => ({
      label: choice.label,
      checked: choice.checked,
      single: true,
      run: () => (choice.checked ? undefined : saveNow(choice.value))
    }));
  }

  function openMenu() {
    if (trigger) toggleMenu(trigger, { heading: label, width: 180, items: menuItems() });
  }

  /** 選單選了就存入 */
  async function saveNow(value: string | number | null) {
    dismissProblem('case.fieldFailed');
    try {
      await editing?.save({ [field]: value === '' ? null : value }, label);
    } catch (reason) {
      console.error('儲存個案資料失敗:', reason);
      showProblem(t('case.fieldFailed', { label }), saveErrorText(reason), 'case.fieldFailed');
    }
  }

  /** 家庭圖：先加入附件，再把參照寫進欄位。原本的檔案仍留在附件分頁 */
  async function chooseFile() {
    dismissProblem('case.fieldFailed');
    try {
      const picked = await pickFiles({
        multiple: false,
        filters: [{ name: t('files.pickerFilter'), extensions: UPLOAD_EXTENSIONS }]
      });
      if (!picked || !editing) return;
      addingFile = true;
      const reference = await addAttachment(fromPath([picked].flat()[0]), item.id);
      await editing.save({ [field]: reference }, label);
      editing.filesChanged();
    } catch (reason) {
      console.error('加入附件失敗:', reason);
      showProblem(
        t('case.fieldFailed', { label }),
        attachmentErrorText(reason),
        'case.fieldFailed'
      );
    } finally {
      addingFile = false;
    }
  }

  const riskTone = $derived(
    item.risk_level === '高' ? 'tn-tag-danger' : item.risk_level === '中' ? 'tn-tag-warning' : ''
  );
  const placeholder = $derived(
    field === 'name'
      ? t('caseForm.name.placeholder')
      : field === 'case_source'
        ? t('caseForm.case_source.placeholder')
        : undefined
  );
</script>

{#snippet content()}
  {#if tagged && filled}<span class="tn-tag {riskTone}">{shown}</span>
  {:else if chips && filled}
    {#each tagsOf(item) as tag (tag)}<span class="tn-tag">#{tag}</span>{/each}
  {:else if chips}{t('record.tags.add')}
  {:else}{shown || t('case.unfilled')}{/if}
{/snippet}

{#if active}
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <span
    class={['editor', heading && 'in-heading', prose && 'wide']}
    bind:this={root}
    {onfocusout}
    onkeydown={onEditorKey}
  >
    {#if kind === 'date'}
      <DateField {label} compact bind:value={text} onpick={() => void finish()} />
    {:else if kind === 'tags'}
      <RecordTags bind:this={tagInput} bind:value={text} ondone={() => void finish()} />
    {:else if kind === 'long'}
      <textarea
        class="tn-input ed long"
        bind:this={area}
        bind:value={text}
        aria-label={label}
        aria-describedby="{uid}-hint"
        oninput={() => (changed() ? editing?.keepDraft(field, text) : editing?.dropDraft(field))}
      ></textarea>
      <span class="cp-row foot">
        <span class="cp-cap" id="{uid}-hint">{t('case.long.hint')}</span>
        <span class="cp-row buttons">
          <Button variant="ghost" onclick={cancel}>{t('common.cancel')}</Button>
          <Button variant="primary" onclick={() => void finish()}>
            {t('common.save')}
          </Button>
        </span>
      </span>
    {:else}
      <input
        class={['tn-input', 'ed', error && 'bad']}
        type="text"
        autocomplete="off"
        spellcheck="false"
        bind:value={text}
        {placeholder}
        aria-label={label}
        aria-invalid={error ? 'true' : undefined}
        aria-describedby={error ? `${uid}-error` : undefined}
        oninput={() => (error = '')}
      />
    {/if}
    {#if error}<span class="er" id="{uid}-error" role="alert">{error}</span>{/if}
  </span>
{:else if addingFile}
  <Loader size="sm" inline label={t('files.adding')} />
{:else}
  <span class={['value', prose && 'wide']}>
    {#if kind}
      <span
        class={['v', !filled && 'nil', prose && 'prose', chips && 'chips', mono && 'cp-mono ink']}
        role="button"
        tabindex="0"
        bind:this={trigger}
        data-editable={isTyped(kind) ? 'typed' : 'menu'}
        aria-label={heading
          ? undefined
          : t('common.field', { name: label, value: shown || t('case.unfilled') })}
        aria-haspopup={isTyped(kind) ? undefined : kind === 'schedule' ? 'dialog' : 'menu'}
        aria-expanded={isTyped(kind) ? undefined : opened ? 'true' : 'false'}
        {onclick}
        onkeydown={onTriggerKey}
      >
        {@render content()}{#if opened && kind !== 'schedule'}<svg
            class="cp-i chevron"
            viewBox="0 0 24 24"
            aria-hidden="true"
          >
            <path d="M6 9l6 6 6-6" />
          </svg>{/if}
      </span>
    {:else}
      <span class={[!filled && 'nil', prose && 'prose', chips && 'chips', mono && 'cp-mono ink']}>
        {@render content()}
      </span>
    {/if}
    {#if masked}
      <button
        type="button"
        class="cp-link"
        aria-label={t(revealed ? 'case.mask.hideLabel' : 'case.mask.showLabel', { label })}
        aria-pressed={revealed ? 'true' : 'false'}
        onclick={() => (revealed = !revealed)}
      >
        {t(revealed ? 'case.mask.hide' : 'case.mask.show')}
      </button>
    {:else if field === 'family_genogram' && filled}
      <button
        type="button"
        class="cp-link"
        aria-label={t('case.files.viewLabel', { name: shown })}
        onclick={() => onopenfile?.(stored())}
      >
        {t('case.files.view')}
      </button>
    {/if}
  </span>
{/if}

{#if scheduling && trigger && editing}
  <ScheduleEditor
    bind:this={scheduleEditor}
    {item}
    {flexible}
    anchor={trigger}
    onsave={async (_caseId, changes) => {
      await editing.save(changes, label);
      scheduling = false;
      trigger?.focus();
    }}
    oncancel={(refocus) => {
      scheduling = false;
      if (refocus) trigger?.focus();
    }}
  />
{/if}

<style>
  /* 尺寸照畫布的 .v、.ed、.er；負的外距讓文字與沒有外框時對齊 */
  .value {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 3px 14px;
    max-width: 100%;
  }
  .v {
    display: inline-block;
    /* 兩側的負外距也算進來，否則會窄 16px，短短幾個字也換行 */
    max-width: calc(100% + 16px);
    box-sizing: border-box;
    margin: -3px -8px;
    padding: 2px 7px;
    border: 1px solid transparent;
    border-radius: 8px;
    cursor: pointer;
    overflow-wrap: anywhere;
  }
  /* 內容照輸入時換行。不能寫在外層的 dd，元件前後的空白會多出一行 */
  .value > span {
    white-space: pre-wrap;
  }
  .v:hover {
    background: var(--surface-hover);
    border-color: var(--line-strong);
  }
  .v:focus-visible,
  .v[aria-expanded='true'] {
    outline: none;
    box-shadow: 0 0 0 2px var(--brand);
  }
  .nil {
    color: var(--ink-muted);
  }
  .ink {
    color: var(--ink);
  }
  .prose {
    max-width: none;
    font-size: 14px;
    line-height: 1.8;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .value.wide,
  .editor.wide,
  .wide .prose {
    display: block;
  }
  .chips {
    display: inline-flex;
    flex-wrap: wrap;
    gap: 6px;
    font-size: 14px;
    line-height: 1.5;
  }
  .v.chips {
    padding-block: 3px;
  }
  .chevron {
    display: inline-block;
    width: 14px;
    height: 14px;
    margin-left: 4px;
    vertical-align: -2px;
  }
  .editor {
    display: block;
  }
  .ed {
    display: block;
    box-sizing: border-box;
    width: calc(100% + 8px);
    height: 29px;
    margin: -3px 0 -3px -8px;
    padding: 0 7px;
    font-size: 14px;
    border-radius: 8px;
  }
  .ed,
  .ed:focus {
    outline: none;
    border-color: var(--brand);
    box-shadow: 0 0 0 3px var(--brand-soft);
  }
  .ed.bad,
  .ed.bad:focus {
    border-color: var(--danger);
    box-shadow: 0 0 0 3px var(--danger-soft);
  }
  .ed.long {
    width: calc(100% + 16px);
    min-height: 0;
    margin: -4px -8px 0;
    padding: 7px;
    line-height: 1.8;
    resize: none;
  }
  /* 與輸入框同寬；卡片較窄時按鈕換到下一行，不擠在同一行 */
  .foot {
    flex-wrap: wrap;
    width: calc(100% + 16px);
    margin: 12px 0 0 -8px;
    gap: 8px;
  }
  .foot .cp-cap {
    padding-left: 8px;
  }
  .buttons {
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 4px;
    margin-left: auto;
    white-space: nowrap;
  }
  .er {
    display: block;
    margin-top: 7px;
    font: 400 13px/1.45 var(--font-sans);
    color: var(--danger);
  }
  /* 姓名與個案代號：字型跟著標題，寬度夠用就好 */
  .in-heading {
    width: 240px;
    max-width: 100%;
  }
  .in-heading .ed {
    height: auto;
    padding: 1px 7px;
    font: inherit;
    color: var(--ink);
  }
</style>
