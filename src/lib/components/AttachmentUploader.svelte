<script module lang="ts">
  // 待上傳的檔案資訊
  export interface PendingFile {
    type: 'file' | 'paste';
    filePath?: string; // 選擇的檔案路徑（type='file' 時使用）
    fileData?: number[]; // 貼上的檔案數據（type='paste' 時使用）
    fileName?: string; // 檔案名稱
    displayName: string; // 顯示名稱
  }
</script>

<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { open } from '@tauri-apps/plugin-dialog';

  // Props
  let {
    caseName,
    fieldLabel,
    currentPath = $bindable(''),
    pendingUpload = $bindable<PendingFile | null>(null),
    onDeleteSuccess
  }: {
    caseName: string;
    fieldLabel: string;
    currentPath?: string;
    pendingUpload?: PendingFile | null;
    onDeleteSuccess?: () => void;
  } = $props();

  // 狀態
  let uploadError = $state<string | null>(null);
  let pasteArea = $state<HTMLDivElement | null>(null);
  let isPasteFocused = $state(false);

  // 檔案選擇（不立即上傳，只記錄）
  async function handleSelectFile() {
    try {
      uploadError = null;

      // 開啟檔案選擇對話框
      const selected = await open({
        multiple: false,
        filters: [
          {
            name: '支援的檔案',
            extensions: ['jpg', 'jpeg', 'png', 'pdf', 'txt', 'docx']
          }
        ]
      });

      if (!selected) return;

      // selected 是字串路徑
      const filePath = typeof selected === 'string' ? selected : selected;

      // 從路徑中提取檔案名稱
      const fileName = filePath.split(/[/\\]/).pop() || '未知檔案';

      // 暫存檔案資訊，不立即上傳
      pendingUpload = {
        type: 'file',
        filePath: filePath,
        displayName: fileName
      };
    } catch (error) {
      console.error('選擇檔案失敗:', error);
      uploadError = String(error);
    }
  }

  // 開啟附件
  async function handleOpenFile() {
    if (!currentPath) return;

    try {
      await invoke('open_attachment', {
        relativePath: currentPath
      });
    } catch (error) {
      console.error('開啟檔案失敗:', error);
      alert(`無法開啟檔案：${error}`);
    }
  }

  // 刪除附件
  async function handleDeleteFile() {
    if (!currentPath) return;

    try {
      // 使用 Tauri 原生對話框確認
      const { ask } = await import('@tauri-apps/plugin-dialog');
      const confirmed = await ask('確定要刪除此附件嗎？', {
        title: '確認刪除',
        kind: 'warning'
      });

      if (!confirmed) return;

      // 使用者確認後才執行刪除
      // 檢查檔案是否存在
      const fileExists = await invoke<boolean>('check_attachment_exists', {
        relativePath: currentPath
      });

      // 執行刪除操作
      if (fileExists) {
        // 檔案存在，刪除實體檔案
        await invoke('delete_attachment_file', {
          relativePath: currentPath
        });
      } else {
        // 檔案不存在，只清空資料庫欄位
        console.log('附件檔案不存在，僅清空資料庫記錄');
      }

      // 刪除完成後才清空 currentPath
      currentPath = '';

      if (onDeleteSuccess) {
        onDeleteSuccess();
      }
    } catch (error) {
      console.error('刪除附件失敗:', error);
      alert(`無法刪除附件：${error}`);
    }
  }

  // 取消選擇（用於待上傳的檔案）
  function handleCancelPending() {
    pendingUpload = null;
    uploadError = null;
  }

  // 取得檔案名稱（從路徑中提取）
  function getFileName(path: string): string {
    if (!path) return '';
    const parts = path.split('/');
    return parts[parts.length - 1];
  }

  // 取得檔案副檔名
  function getFileExtension(fileName: string): string {
    if (!fileName) return '';
    const parts = fileName.split('.');
    return parts.length > 1 ? parts[parts.length - 1].toLowerCase() : '';
  }

  // 取得檔案類型圖示
  function getFileIcon(fileName: string): string {
    const ext = getFileExtension(fileName);

    switch (ext) {
      case 'jpg':
      case 'jpeg':
      case 'png':
        return '🖼️';
      case 'pdf':
        return '📄';
      case 'txt':
        return '📝';
      case 'docx':
      case 'doc':
        return '📘';
      default:
        return '📎';
    }
  }

  // 處理 Ctrl+V 貼上（支援圖片、PDF、TXT、DOC）
  async function handlePaste(event: ClipboardEvent) {
    const items = event.clipboardData?.items;
    if (!items) return;

    uploadError = null;

    for (let i = 0; i < items.length; i++) {
      const item = items[i];

      // 處理圖片檔案
      if (item.type.startsWith('image/')) {
        event.preventDefault();
        await handlePasteImage(item);
        break;
      }

      // 處理其他類型檔案（PDF、TXT、DOC 等）
      if (item.kind === 'file') {
        event.preventDefault();
        const file = item.getAsFile();
        if (file) {
          await handlePasteFile(file);
          break;
        }
      }
    }
  }

  // 處理貼上的圖片
  async function handlePasteImage(item: DataTransferItem) {
    const file = item.getAsFile();
    if (!file) return;

    try {
      // 將圖片轉換為字節陣列
      const arrayBuffer = await file.arrayBuffer();
      const uint8Array = new Uint8Array(arrayBuffer);

      // 生成檔案名稱
      const timestamp = new Date().getTime();
      const extension = file.type.split('/')[1] || 'png';
      const fileName = `pasted_image_${timestamp}.${extension}`;

      // 暫存檔案資訊
      pendingUpload = {
        type: 'paste',
        fileData: Array.from(uint8Array),
        fileName: fileName,
        displayName: fileName
      };
    } catch (error) {
      console.error('處理貼上圖片失敗:', error);
      uploadError = String(error);
    }
  }

  // 處理貼上的其他檔案（PDF、TXT、DOC）
  async function handlePasteFile(file: File) {
    try {
      // 檢查檔案類型
      const allowedTypes = [
        'application/pdf',
        'text/plain',
        'application/msword',
        'application/vnd.openxmlformats-officedocument.wordprocessingml.document'
      ];

      const fileExtension = file.name.split('.').pop()?.toLowerCase();
      const allowedExtensions = ['pdf', 'txt', 'doc', 'docx'];

      if (!allowedTypes.includes(file.type) && !allowedExtensions.includes(fileExtension || '')) {
        uploadError = '不支援的檔案類型，僅支援 PDF、TXT、DOC、DOCX';
        return;
      }

      // 檢查檔案大小（10MB 限制）
      if (file.size > 10 * 1024 * 1024) {
        uploadError = '檔案大小超過 10MB 限制';
        return;
      }

      // 將檔案轉換為字節陣列
      const arrayBuffer = await file.arrayBuffer();
      const uint8Array = new Uint8Array(arrayBuffer);

      // 生成檔案名稱
      const timestamp = new Date().getTime();
      const extension = fileExtension || 'bin';
      const fileName = `pasted_file_${timestamp}.${extension}`;

      // 暫存檔案資訊
      pendingUpload = {
        type: 'paste',
        fileData: Array.from(uint8Array),
        fileName: fileName,
        displayName: file.name || fileName
      };
    } catch (error) {
      console.error('處理貼上檔案失敗:', error);
      uploadError = String(error);
    }
  }

  // 生命週期：註冊全域貼上事件
  $effect(() => {
    if (pasteArea && !currentPath && !pendingUpload) {
      const handleGlobalPaste = (e: ClipboardEvent) => {
        if (isPasteFocused) {
          handlePaste(e);
        }
      };

      window.addEventListener('paste', handleGlobalPaste);

      return () => {
        window.removeEventListener('paste', handleGlobalPaste);
      };
    }
  });
</script>

<div class="attachment-uploader">
  <label class="block text-sm font-medium text-warm-gray-700 mb-2">
    {fieldLabel}
    <span class="text-xs text-warm-gray-500 ml-2">支援：JPG, PNG, PDF, TXT, DOCX（最大 10MB）</span>
  </label>
  {#if pendingUpload}
    <p class="text-xs text-yellow-600 mb-2">💡 若檔案較大，點擊儲存後需要較長時間，請耐心等候</p>
  {/if}

  {#if currentPath}
    <!-- 已上傳的檔案 -->
    <div class="flex items-center gap-3 p-3 bg-cream-50 border border-warm-gray-300 rounded-lg">
      <span class="text-2xl">{getFileIcon(currentPath)}</span>
      <div class="flex-1 min-w-0">
        <p class="text-sm font-medium text-warm-gray-900 truncate">
          {getFileName(currentPath)}
        </p>
        {#if !currentPath.startsWith('attachment:')}
          <!-- 尚未移入資料庫的舊版附件，顯示原本的位置 -->
          <p class="text-xs text-warm-gray-500">
            {currentPath}
          </p>
        {/if}
      </div>
      <div class="flex gap-2">
        <button
          type="button"
          onclick={handleOpenFile}
          class="px-3 py-1 text-sm bg-brand-primary hover:bg-brand-coral-light text-white rounded transition-colors"
        >
          開啟
        </button>
        <button
          type="button"
          onclick={handleDeleteFile}
          class="px-3 py-1 text-sm bg-red-500 hover:bg-red-600 text-white rounded transition-colors"
        >
          刪除
        </button>
      </div>
    </div>
  {:else if pendingUpload}
    <!-- 待上傳的檔案 -->
    <div class="flex items-center gap-3 p-3 bg-yellow-50 border border-yellow-300 rounded-lg">
      <span class="text-2xl">{getFileIcon(pendingUpload.displayName)}</span>
      <div class="flex-1 min-w-0">
        <p class="text-sm font-medium text-warm-gray-900 truncate">
          {pendingUpload.displayName}
        </p>
        <p class="text-xs text-yellow-600">待儲存時上傳</p>
      </div>
      <button
        type="button"
        onclick={handleCancelPending}
        class="px-3 py-1 text-sm bg-warm-gray-400 hover:bg-warm-gray-500 text-white rounded transition-colors"
      >
        取消
      </button>
    </div>
  {:else}
    <!-- 尚未上傳 -->
    <div class="flex items-center gap-3">
      <button
        type="button"
        onclick={handleSelectFile}
        class="px-4 py-2 bg-warm-gray-100 hover:bg-warm-gray-200 text-warm-gray-700 rounded-lg border border-warm-gray-300 transition-colors"
      >
        選擇檔案
      </button>
      <div
        bind:this={pasteArea}
        tabindex="0"
        onfocus={() => (isPasteFocused = true)}
        onblur={() => (isPasteFocused = false)}
        class="px-4 py-2 text-sm text-warm-gray-600 border-2 border-dashed border-warm-gray-300 rounded-lg hover:border-brand-primary transition-colors cursor-pointer focus:outline-none focus:border-brand-primary focus:ring-2 focus:ring-brand-primary focus:ring-opacity-50"
      >
        {#if isPasteFocused}
          <span class="text-brand-primary font-medium">按 Ctrl+V 貼上檔案</span>
        {:else}
          <span>點擊此處後按 Ctrl+V 貼上檔案</span>
        {/if}
      </div>
    </div>
  {/if}

  {#if uploadError}
    <p class="mt-2 text-sm text-red-600">
      {uploadError}
    </p>
  {/if}
</div>

<style>
  .attachment-uploader {
    margin-bottom: 1rem;
  }
</style>
