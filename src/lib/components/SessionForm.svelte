<script lang="ts">
  import { toYmd } from '#lib/today/schedule.ts';
  import { invoke } from '@tauri-apps/api/core';
  import { ask } from '@tauri-apps/plugin-dialog';
  import { onDestroy, onMount } from 'svelte';
  import type { Session, Case } from '#lib/types.ts';
  import { createDraft } from '#lib/drafts.ts';

  let {
    caseId,
    sessionData,
    caseData,
    initialDate,
    initialTime,
    onSaved,
    onCancel
  }: {
    caseId: number;
    sessionData?: Session | null;
    caseData?: Case | null;
    /** 新增紀錄時預先帶入的日期（YYYY-MM-DD）與時間（HH:MM），例如從今日頁按「寫紀錄」 */
    initialDate?: string;
    initialTime?: string;
    onSaved: () => void;
    onCancel: () => void;
  } = $props();

  // 表單元素引用
  let formElement: HTMLFormElement;

  // 判斷是新增還是編輯模式
  const isEditMode = !!sessionData;

  // 自動儲存的草稿存在加密資料庫：編輯時一筆紀錄一份，新增時一位個案一份
  const draft =
    isEditMode && sessionData
      ? createDraft({ kind: 'edit_session', caseId, sessionId: sessionData.id })
      : createDraft({ kind: 'new_session', caseId });
  // 舊版的新增紀錄草稿不分個案，升級時移入後放在這裡，被取用或捨棄後即刪除
  const sharedDraft = isEditMode ? null : createDraft({ kind: 'new_session' });

  // 預設模板
  const defaultNotesTemplate = `晤談內容：

評估：

後續計畫（下次晤談註記）：
`;

  const defaultPsychologistNotesTemplate = `對晤談的想法：

困惑/好奇/疑問：

督導意見：
`;

  // 新增紀錄的預設日期與時間：有指定就用指定的，否則是今天與個案的固定時段。
  // 日期用本地時間（toISOString 是 UTC，在台灣早上八點前會變成前一天）。
  // svelte-ignore state_referenced_locally
  const defaultDate = initialDate || toYmd(new Date());
  // svelte-ignore state_referenced_locally
  const defaultTime =
    initialTime ||
    (!sessionData && caseData && !caseData.is_flexible_time && caseData.recurr_start_time
      ? caseData.recurr_start_time
      : '');

  // 表單狀態
  let sessionDate = $state(sessionData?.session_date || defaultDate);
  let sessionTime = $state(sessionData?.session_time ? sessionData.session_time : defaultTime);
  let title = $state(sessionData?.title || '');
  let notes = $state(sessionData?.notes || defaultNotesTemplate);
  let psychologistNotes = $state(
    sessionData?.psychologist_notes || defaultPsychologistNotesTemplate
  );

  // 記錄初始值，用來判斷是否有真正的變更
  const initialValues = {
    sessionDate: sessionData?.session_date || defaultDate,
    sessionTime: sessionData?.session_time ? sessionData.session_time : defaultTime,
    title: sessionData?.title || '',
    notes: sessionData?.notes || defaultNotesTemplate,
    psychologistNotes: sessionData?.psychologist_notes || defaultPsychologistNotesTemplate
  };

  // 標記是否已經載入完成（避免初始化時觸發自動儲存）
  let isInitialized = $state(false);

  // 監聽 Ctrl+S 存檔事件
  onMount(() => {
    // 載入自動儲存的資料；詢問結束後才開始自動儲存
    (async () => {
      try {
        let source = draft;
        let savedData = await draft.load();
        if (savedData === null && sharedDraft) {
          savedData = await sharedDraft.load();
          source = sharedDraft;
        }
        if (savedData === null) return;

        let parsed;
        try {
          parsed = JSON.parse(savedData);
        } catch {
          await source.discard();
          return;
        }

        // 檢查自動儲存的資料是否與當前初始值不同
        const hasChanges =
          parsed.sessionDate !== initialValues.sessionDate ||
          parsed.sessionTime !== initialValues.sessionTime ||
          parsed.title !== initialValues.title ||
          parsed.notes !== initialValues.notes ||
          parsed.psychologistNotes !== initialValues.psychologistNotes;

        if (!hasChanges) {
          // 如果自動儲存的資料與初始值相同，直接清除
          await source.discard();
          return;
        }

        const shouldRestore = await ask('發現此紀錄有未儲存的編輯，是否要恢復？', {
          title: '恢復資料',
          kind: 'info'
        });

        if (shouldRestore) {
          // 恢復表單欄位
          if (parsed.sessionDate) sessionDate = parsed.sessionDate;
          if (parsed.sessionTime) sessionTime = parsed.sessionTime;
          if (parsed.title) title = parsed.title;
          if (parsed.notes) notes = parsed.notes;
          if (parsed.psychologistNotes) psychologistNotes = parsed.psychologistNotes;
          // 取自共用草稿時，內容之後會存成這位個案自己的草稿
          if (source !== draft) await source.discard();
        } else {
          // 使用者選擇不恢復，清除草稿並重置為初始值
          await source.discard();
          sessionDate = initialValues.sessionDate;
          sessionTime = initialValues.sessionTime;
          title = initialValues.title;
          notes = initialValues.notes;
          psychologistNotes = initialValues.psychologistNotes;
        }
      } catch {
        console.error('載入自動儲存失敗');
      } finally {
        // 初始化完成，開始啟用自動儲存
        isInitialized = true;
      }
    })();

    function handleSaveEvent() {
      // 只有當前表單的父容器可見時才提交
      if (formElement && formElement.offsetParent !== null) {
        handleSubmit();
      }
    }

    window.addEventListener('app-save-trigger', handleSaveEvent);

    return () => {
      window.removeEventListener('app-save-trigger', handleSaveEvent);
    };
  });

  // 離開表單時，把還沒寫入的草稿寫入資料庫
  onDestroy(() => {
    void draft.flush();
  });

  // 自動儲存表單變更
  $effect(() => {
    // 只有在初始化完成後才開始自動儲存
    if (!isInitialized) return;

    // 檢查是否有任何欄位與初始值不同
    const hasChanges =
      sessionDate !== initialValues.sessionDate ||
      sessionTime !== initialValues.sessionTime ||
      title !== initialValues.title ||
      notes !== initialValues.notes ||
      psychologistNotes !== initialValues.psychologistNotes;

    if (hasChanges) {
      const formData = {
        sessionDate,
        sessionTime,
        title,
        notes,
        psychologistNotes
      };
      draft.save(JSON.stringify(formData));
    }
  });

  async function handleSubmit() {
    // 必填驗證
    if (!sessionDate) {
      alert('諮商日期為必填欄位！');
      return;
    }

    try {
      if (isEditMode && sessionData) {
        // 編輯模式
        const updatedSession: Session = {
          id: sessionData.id,
          case_id: sessionData.case_id,
          session_date: sessionDate,
          session_time: sessionTime || null,
          title: title || null,
          notes: notes || null,
          psychologist_notes: psychologistNotes || null,
          created_at: sessionData.created_at
        };

        await invoke('update_session', { sessionData: updatedSession });
        alert('諮商紀錄已更新！');
      } else {
        // 新增模式
        await invoke('add_session', {
          caseId,
          sessionDate,
          sessionTime: sessionTime || '',
          title: title || '',
          notes: notes || '',
          psychologistNotes: psychologistNotes || ''
        });
        alert('諮商紀錄已新增！');
      }

      // 清除自動儲存
      await draft.discard();

      onSaved();
    } catch (error) {
      console.error(error);
      alert(`儲存諮商紀錄失敗：${error}`);
    }
  }
</script>

<div class="bg-cream-50 p-6 rounded-lg shadow-md">
  <h3 class="text-lg font-bold text-warm-gray-900 mb-4">
    {isEditMode ? '編輯諮商紀錄' : '新增諮商紀錄'}
  </h3>

  <form bind:this={formElement} onsubmit={handleSubmit} class="space-y-4">
    <div class="grid grid-cols-1 md:grid-cols-2 gap-4">
      <div>
        <label for="sessionDate" class="block text-sm font-medium text-warm-gray-700">
          諮商日期 *
        </label>
        <input
          type="date"
          id="sessionDate"
          bind:value={sessionDate}
          class="mt-1 block w-full rounded-lg border-warm-gray-400 py-2 px-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
        />
      </div>

      <div>
        <label for="sessionTime" class="block text-sm font-medium text-warm-gray-700">
          諮商時間
        </label>
        <input
          type="time"
          id="sessionTime"
          bind:value={sessionTime}
          class="mt-1 block w-full rounded-lg border-warm-gray-400 py-2 px-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
        />
      </div>
    </div>

    <div>
      <label for="title" class="block text-sm font-medium text-warm-gray-700">標題</label>
      <input
        type="text"
        id="title"
        bind:value={title}
        placeholder="例：第 5 次晤談、初談"
        class="mt-1 block w-full rounded-lg border-warm-gray-400 py-2 px-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
      />
    </div>

    <div>
      <label for="notes" class="block text-sm font-medium text-warm-gray-700">諮商紀錄</label>
      <textarea
        id="notes"
        bind:value={notes}
        rows="12"
        placeholder="個案晤談內容、觀察、討論主題等..."
        class="mt-1 block w-full rounded-lg border-warm-gray-400 py-2 px-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
      ></textarea>
    </div>

    <div>
      <label for="psychologistNotes" class="block text-sm font-medium text-warm-gray-700">
        心理師札記
      </label>
      <textarea
        id="psychologistNotes"
        bind:value={psychologistNotes}
        rows="12"
        placeholder="個人反思、督導筆記、待處理事項等..."
        class="mt-1 block w-full rounded-lg border-warm-gray-400 py-2 px-3 bg-cream-50 shadow-md focus:border-brand-primary focus:ring-2 focus:ring-brand-primary transition sm:text-sm"
      ></textarea>
    </div>

    <div class="flex justify-end gap-3 pt-4">
      <button
        type="button"
        onclick={onCancel}
        class="bg-warm-gray-300 hover:bg-warm-gray-400 text-warm-gray-800 font-bold py-2 px-4 rounded-lg shadow-md transition-all"
      >
        取消
      </button>
      <button
        type="submit"
        class="bg-brand-primary hover:bg-brand-coral-light text-white font-bold py-2 px-4 rounded-lg shadow-md transition-all"
      >
        儲存
      </button>
    </div>
  </form>
</div>
