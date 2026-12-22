// 檔案路徑: src/lib/fieldConfig.ts
// 欄位元數據配置檔

export interface FieldMetadata {
  name: string;
  label: string;
  type: 'text' | 'select' | 'date' | 'textarea' | 'number' | 'time' | 'file';
  category: string;
  required: boolean;
  options?: string[]; // 用於 select
  placeholder?: string;
  min?: number;
  max?: number;
  rows?: number; // 用於 textarea
  disabled?: boolean;
  hint?: string; // 欄位提示文字
  readonly?: boolean; // 唯讀欄位
  displayOnly?: boolean; // 只在詳細資訊頁面顯示，不在表單中顯示
}

// 欄位配置陣列（39 個可配置欄位，不包含 id 和 created_at）
export const FIELD_CONFIGS: FieldMetadata[] = [
  // === 基本資訊 ===
  // client_id 和 name 是必填欄位，在表單中固定顯示，不可配置

  {
    name: 'gender',
    label: '性別',
    type: 'select',
    category: '基本資訊',
    required: false,
    options: ['男', '女', '其他']
  },
  {
    name: 'birth_date',
    label: '出生日期',
    type: 'date',
    category: '基本資訊',
    required: false
  },
  {
    name: 'identifier_no',
    label: '身分證字號/學號',
    type: 'text',
    category: '基本資訊',
    required: false
  },

  // === 聯絡方式 ===
  {
    name: 'phone',
    label: '電話',
    type: 'text',
    category: '聯絡方式',
    required: false,
    placeholder: '例如：0912-345-678'
  },
  {
    name: 'email',
    label: 'Email',
    type: 'text',
    category: '聯絡方式',
    required: false,
    placeholder: '例如：example@email.com'
  },
  {
    name: 'address',
    label: '地址',
    type: 'text',
    category: '聯絡方式',
    required: false
  },

  // === 個案管理 ===
  {
    name: 'risk_level',
    label: '危機程度',
    type: 'select',
    category: '個案管理',
    required: false,
    options: ['無', '低', '中', '高']
  },
  {
    name: 'report_status',
    label: '通報狀況',
    type: 'select',
    category: '個案管理',
    required: false,
    options: ['不適用', '未通報', '已通報']
  },
  {
    name: 'case_status',
    label: '個案狀態',
    type: 'select',
    category: '個案管理',
    required: false,
    options: ['即將開案', '晤談中', '結案', '取消', '轉介']
  },
  {
    name: 'case_manager',
    label: '個管',
    type: 'text',
    category: '個案管理',
    required: false
  },
  {
    name: 'case_open_date',
    label: '開案日期',
    type: 'date',
    category: '個案管理',
    required: false
  },
  {
    name: 'case_close_date',
    label: '結案日期',
    type: 'date',
    category: '個案管理',
    required: false
  },
  {
    name: 'case_close_reason',
    label: '結案原因',
    type: 'textarea',
    category: '個案管理',
    required: false,
    rows: 3
  },
  {
    name: 'case_source',
    label: '個案來源',
    type: 'text',
    category: '個案管理',
    required: false,
    placeholder: '例如：自行求助、轉介'
  },
  {
    name: 'leave_count',
    label: '請假次數',
    type: 'text',
    category: '個案管理',
    required: false,
    readonly: true,
    displayOnly: true // 只在詳細資訊頁面顯示，不在表單中顯示
  },

  // === 晤談資訊 ===
  {
    name: 'recurr_day_of_week',
    label: '固定諮商日(1-7)',
    type: 'number',
    category: '晤談資訊',
    required: false,
    min: 1,
    max: 7,
    placeholder: '1=週一'
  },
  {
    name: 'recurr_start_time',
    label: '固定開始時間',
    type: 'time',
    category: '晤談資訊',
    required: false
  },
  {
    name: 'is_flexible_time',
    label: '不固定晤談時間',
    type: 'select',
    category: '晤談資訊',
    required: false,
    options: ['是', '否']
  },
  {
    name: 'is_recorded',
    label: '同意諮商錄音',
    type: 'select',
    category: '晤談資訊',
    required: false,
    options: ['是', '否']
  },
  {
    name: 'counseling_location',
    label: '晤談地點',
    type: 'text',
    category: '晤談資訊',
    required: false,
    placeholder: '例如：諮商室 A'
  },

  // === 緊急聯絡人 ===
  {
    name: 'emergency_contact_name',
    label: '緊急聯絡人姓名',
    type: 'text',
    category: '緊急聯絡人',
    required: false
  },
  {
    name: 'emergency_contact_relation',
    label: '緊急聯絡人關係',
    type: 'text',
    category: '緊急聯絡人',
    required: false,
    placeholder: '例如：父親、母親、配偶'
  },
  {
    name: 'emergency_contact_phone',
    label: '緊急聯絡人電話',
    type: 'text',
    category: '緊急聯絡人',
    required: false
  },

  // === 專業背景 ===
  {
    name: 'occupation',
    label: '職業',
    type: 'text',
    category: '專業背景',
    required: false
  },
  {
    name: 'education_level',
    label: '教育程度',
    type: 'select',
    category: '專業背景',
    required: false,
    options: ['國小', '國中', '高中職', '專科', '大學', '碩士', '博士', '其他']
  },
  {
    name: 'department',
    label: '系級',
    type: 'text',
    category: '基本資訊',
    required: false,
    placeholder: '例如：數學系一'
  },

  // === 家庭背景 ===
  {
    name: 'family_situation',
    label: '家庭現況',
    type: 'textarea',
    category: '家庭背景',
    required: false,
    rows: 3,
    placeholder: '描述家庭現況...'
  },
  {
    name: 'family_genogram',
    label: '家庭圖',
    type: 'file',
    category: '家庭背景',
    required: false,
    hint: '支援格式：JPG, PNG, PDF, TXT, DOCX'
  },

  // === 服務資訊 ===
  {
    name: 'service_plan',
    label: '使用方案',
    type: 'text',
    category: '服務資訊',
    required: false,
    placeholder: '例如：青壯方案、學生方案...'
  },

  // === 臨床資訊 ===
  {
    name: 'case_conceptualization',
    label: '個案概念化',
    type: 'textarea',
    category: '臨床資訊',
    required: false,
    rows: 5,
    placeholder: '請描述個案概念化...'
  },
  {
    name: 'psychiatric_diagnosis',
    label: '精神科診斷',
    type: 'text',
    category: '臨床資訊',
    required: false,
    placeholder: '例如：DSM-5 診斷代碼'
  },
  {
    name: 'medication',
    label: '用藥資訊',
    type: 'textarea',
    category: '臨床資訊',
    required: false,
    rows: 3,
    placeholder: '目前使用的藥物及劑量...'
  },
  {
    name: 'medical_history',
    label: '病史',
    type: 'textarea',
    category: '臨床資訊',
    required: false,
    rows: 3,
    placeholder: '相關醫療病史...'
  },

  // === 相關人員 ===
  {
    name: 'related_person_name',
    label: '相關人員姓名',
    type: 'text',
    category: '相關人員',
    required: false,
    placeholder: '例如：照顧者、監護人'
  },
  {
    name: 'related_person_role',
    label: '相關人員角色',
    type: 'text',
    category: '相關人員',
    required: false,
    placeholder: '例如：主要照顧者'
  },
  {
    name: 'professional_contact',
    label: '專業人員聯絡資訊',
    type: 'textarea',
    category: '相關人員',
    required: false,
    rows: 3,
    placeholder: '其他專業人員（醫師、社工等）聯絡方式...'
  },

  // === 其他資訊 ===
  {
    name: 'case_tags',
    label: '個案標籤',
    type: 'text',
    category: '其他資訊',
    required: false,
    placeholder: '例如：#大學生 #高風險 #自殺風險',
    hint: '使用 # 符號標註標籤'
  },
  {
    name: 'remarks',
    label: '備註',
    type: 'textarea',
    category: '其他資訊',
    required: false,
    rows: 3,
    placeholder: '其他需要記錄的資訊...'
  },
  {
    name: 'attachment_1',
    label: '附件 1',
    type: 'file',
    category: '其他資訊',
    required: false,
    hint: '支援格式：JPG, PNG, PDF, TXT, DOCX'
  },
  {
    name: 'attachment_2',
    label: '附件 2',
    type: 'file',
    category: '其他資訊',
    required: false,
    hint: '支援格式：JPG, PNG, PDF, TXT, DOCX'
  },
  {
    name: 'attachment_3',
    label: '附件 3',
    type: 'file',
    category: '其他資訊',
    required: false,
    hint: '支援格式：JPG, PNG, PDF, TXT, DOCX'
  }
];

// 取得所有欄位分類
export function getFieldCategories(): string[] {
  const categories = new Set(FIELD_CONFIGS.map((field) => field.category));
  return Array.from(categories);
}

// 根據分類取得欄位
export function getFieldsByCategory(category: string): FieldMetadata[] {
  return FIELD_CONFIGS.filter((field) => field.category === category);
}

// 根據欄位名稱取得欄位元數據
export function getFieldMetadata(fieldName: string): FieldMetadata | undefined {
  return FIELD_CONFIGS.find((field) => field.name === fieldName);
}

// 將 snake_case 轉換為 camelCase（用於前端狀態變數）
export function snakeToCamel(str: string): string {
  return str.replace(/_([a-z])/g, (_, letter) => letter.toUpperCase());
}

// 將 camelCase 轉換為 snake_case（用於後端 API）
export function camelToSnake(str: string): string {
  return str.replace(/[A-Z]/g, (letter) => `_${letter.toLowerCase()}`);
}

// 欄位分類順序（用於表單渲染）
export const CATEGORY_ORDER = [
  '基本資訊',
  '家庭背景',
  '聯絡方式',
  '個案管理',
  '晤談資訊',
  '緊急聯絡人',
  '專業背景',
  '服務資訊',
  '臨床資訊',
  '相關人員',
  '其他資訊'
];
