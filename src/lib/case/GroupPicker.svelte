<!--
  選擇個案要放在側欄的哪些群組（由個案頁「更多操作」開啟）。可以順便新增群組。
  按「儲存」才會存入個案所屬的群組；新增的群組則是當下就建立。
-->
<script lang="ts">
  import './case.css';
  import { t } from '#lib/i18n/index.svelte.ts';
  import {
    createGroup,
    GROUP_NAME_MAX,
    groupErrorText,
    setCaseGroups,
    sidebar
  } from '#lib/shell/sidebarData.svelte.ts';
  import Button from '#lib/ui/Button.svelte';
  import Dialog from '#lib/ui/Dialog.svelte';
  import { showToast } from '#lib/ui/toast.svelte.ts';
  import { isInputMethodKey } from '#lib/ui/composing.ts';

  type Props = {
    open: boolean;
    caseId: number;
    name: string;
  };
  let { open = $bindable(), caseId, name }: Props = $props();

  let selected = $state<number[]>([]);
  let newName = $state('');
  let nameError = $state('');
  let failed = $state('');
  let busy = $state(false);

  // 每次開啟時帶入目前所屬的群組
  $effect(() => {
    if (open) {
      selected = sidebar.groups
        .filter((group) => group.members.some((member) => member.id === caseId))
        .map((group) => group.id);
      newName = '';
      nameError = '';
      failed = '';
    }
  });

  function toggle(groupId: number, checked: boolean) {
    selected = checked
      ? [...selected.filter((id) => id !== groupId), groupId]
      : selected.filter((id) => id !== groupId);
  }

  async function addGroup() {
    if (busy) return;
    if (!newName.trim()) {
      nameError = groupErrorText('GROUP_NAME_EMPTY');
      return;
    }
    busy = true;
    try {
      const id = await createGroup(newName);
      selected = [...selected, id];
      newName = '';
      nameError = '';
    } catch (error) {
      nameError = groupErrorText(error);
    } finally {
      busy = false;
    }
  }

  async function save() {
    if (busy) return;
    busy = true;
    try {
      const undo = await setCaseGroups(caseId, selected);
      showToast(t('groupPicker.saved'), { action: { label: t('common.undo'), run: undo } });
      open = false;
    } catch (error) {
      console.error('儲存個案的群組失敗:', error);
      failed = t('sidebar.failed');
    } finally {
      busy = false;
    }
  }
</script>

<Dialog bind:open title={t('groupPicker.title', { name })} dismissible={!busy}>
  <div class="cp-col content">
    {#if sidebar.groups.length === 0}
      <p class="cp-cap">{t('groupPicker.none')}</p>
    {:else}
      <div class="cp-col groups" role="group" aria-label={t('groupPicker.groups')}>
        {#each sidebar.groups as group (group.id)}
          <label class="tn-check">
            <input
              type="checkbox"
              checked={selected.includes(group.id)}
              onchange={(event) => toggle(group.id, event.currentTarget.checked)}
            />
            <span class="name">{group.name}</span>
          </label>
        {/each}
      </div>
    {/if}
    <div class="cp-col add" class:tn-field-error={!!nameError}>
      <div class="cp-row add-row">
        <input
          class="tn-input"
          bind:value={newName}
          oninput={() => (nameError = '')}
          onkeydown={(event) => {
            // 正在選字（注音、拼音）時按的 Enter 屬於輸入法
            if (isInputMethodKey(event)) return;
            if (event.key === 'Enter') {
              event.preventDefault();
              void addGroup();
            }
          }}
          maxlength={GROUP_NAME_MAX}
          placeholder={t('sidebar.group.name')}
          aria-label={t('sidebar.group.new')}
          aria-invalid={nameError ? 'true' : undefined}
          autocomplete="off"
          spellcheck="false"
        />
        <Button onclick={() => void addGroup()} disabled={busy}>{t('sidebar.group.new')}</Button>
      </div>
      {#if nameError}<span class="tn-hint" role="alert">{nameError}</span>{/if}
    </div>
    {#if failed}<p class="cp-cap" role="alert">{failed}</p>{/if}
  </div>
  {#snippet actions()}
    <Button onclick={() => (open = false)} disabled={busy}>{t('common.cancel')}</Button>
    <Button variant="primary" disabled={busy} onclick={() => void save()}>
      {t('groupPicker.save')}
    </Button>
  {/snippet}
</Dialog>

<style>
  .content {
    gap: 14px;
  }
  .groups {
    gap: 10px;
    max-height: 240px;
    overflow-y: auto;
  }
  .name {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .add {
    gap: 6px;
    padding-top: 14px;
    border-top: 1px solid var(--line);
  }
  .add-row {
    gap: 8px;
  }
  .add-row .tn-input {
    flex: 1;
    min-width: 0;
  }
</style>
