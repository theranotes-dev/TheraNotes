// 檔案路徑: src/lib/types.ts

export interface Case {
  // 基本資訊
  id: number;
  client_id: string;
  name: string;
  gender: string;
  birth_date: string;
  identifier_no: string;

  // 聯絡方式
  phone: string | null;
  email: string | null;
  address: string | null;

  // 個案管理
  risk_level: string | null;
  report_status: string | null;
  case_status: string;
  case_manager: string | null;
  case_open_date: string | null;
  case_close_date: string | null;
  case_close_reason: string | null;
  case_source: string | null;

  // 晤談資訊
  is_recorded: number;
  recurr_day_of_week: number | null;
  recurr_start_time: string | null;
  is_flexible_time: number; // 0: 固定時間, 1: 不固定時間
  counseling_location: string | null;

  // 緊急聯絡人
  emergency_contact_name: string | null;
  emergency_contact_relation: string | null;
  emergency_contact_phone: string | null;

  // 專業背景
  occupation: string | null;
  education_level: string | null;
  department: string | null;

  // 家庭背景
  family_situation: string | null;
  family_genogram: string | null;

  // 服務資訊
  service_plan: string | null;

  // 臨床資訊
  case_conceptualization: string | null;
  psychiatric_diagnosis: string | null;
  medication: string | null;
  medical_history: string | null;

  // 相關人員
  related_person_name: string | null;
  related_person_role: string | null;
  professional_contact: string | null;

  // 其他資訊
  case_tags: string | null;
  remarks: string | null;
  attachment_1: string | null;
  attachment_2: string | null;
  attachment_3: string | null;

  // 統計資訊
  leave_count?: number;

  created_at: string;
}

export interface Session {
  id: number;
  case_id: number;
  session_date: string;
  session_time: string | null;
  title: string | null;
  notes: string | null;
  psychologist_notes: string | null;
  created_at: string;
}

export interface Appointment {
  id: number;
  case_id: number;
  appointment_date: string;
  appointment_time: string;
  duration: number;
  status: 'scheduled' | 'cancelled' | 'completed';
  is_from_recurring: boolean;
  notes: string | null;
  created_at: string;
  updated_at: string;
}

// --- 行事曆相關介面 ---

export interface CalendarAdjustment {
  type: 'reschedule' | 'leave';
  originalDay: number;
  originalTime: string;
  newDay?: number;
  newTime?: string;
  duration: number;
}

export interface WeekAdjustments {
  [caseId: string]: CalendarAdjustment;
}

export interface CalendarAdjustmentsData {
  adjustments: {
    [weekKey: string]: WeekAdjustments;
  };
}

export interface WeekInfo {
  weekKey: string;
  weekNumber: number;
  year: number;
  startDate: Date;
  endDate: Date;
  isCurrentWeek: boolean;
  isAdjustable: boolean;
  isPast: boolean;
}

// --- 使用導覽系統相關介面 ---

/**
 * 導覽步驟位置
 */
export type TourPlacement = 'top' | 'bottom' | 'left' | 'right' | 'center';

/**
 * 導覽步驟
 */
export interface TourStep {
  /** 步驟標題 */
  title: string;
  /** 步驟描述 */
  description: string;
  /** 要高亮的元素選擇器 */
  selector: string;
  /** 提示卡片相對於高亮元素的位置 */
  placement: TourPlacement;
  /** 可選：進入此步驟時執行的動作 */
  action?: TourAction;
  /** 可選：為高亮元素添加的類別 */
  highlightClass?: string;
}

/** 導覽步驟可執行的動作 */
export interface TourAction {
  /** 動作類型 */
  type: 'open-settings' | 'switch-settings-tab' | 'custom';
  /** 動作參數 */
  payload?: any;
}

