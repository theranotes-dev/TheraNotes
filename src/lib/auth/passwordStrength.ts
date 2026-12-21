// 密碼強度的粗略估計，只用來顯示強度條（畫布 A22、A32、A48），不作為能否送出的條件。
// 依長度與用到的字元種類分四級；全部是同一個字元時一律算最弱。

export type StrengthLevel = 'weak' | 'fair' | 'good' | 'strong';

const LEVELS: StrengthLevel[] = ['weak', 'fair', 'good', 'strong'];

/** 0 表示還沒輸入，1 至 4 對應弱、尚可、良好、強。 */
export function passwordScore(password: string): 0 | 1 | 2 | 3 | 4 {
  const length = [...password].length;
  if (length === 0) return 0;
  if (new Set(password).size === 1) return 1;

  const kinds = [/[a-z]/, /[A-Z]/, /\d/, /[^a-zA-Z\d]/].filter((kind) =>
    kind.test(password)
  ).length;

  if (length >= 16 && kinds >= 3) return 4;
  if (length >= 12 && kinds >= 2) return 3;
  if (length >= 8 && kinds >= 3) return 3;
  if (length >= 8) return 2;
  return 1;
}

export function strengthLevel(score: number): StrengthLevel | null {
  return score >= 1 && score <= 4 ? LEVELS[score - 1] : null;
}
