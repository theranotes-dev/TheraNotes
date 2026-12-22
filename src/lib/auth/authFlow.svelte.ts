// 登入前的畫面有沒有做到一半、不能中斷的事：正在解鎖或升級、還原碼還沒保存、正在重設密碼。
// 這時從檔案總管或 Finder 開啟另一個資料庫，要等做完才處理（見 shell/OpenedFile.svelte）。
export const authFlow = $state({ occupied: true });
