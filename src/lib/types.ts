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
  /** 固定時段每幾週一次：1 是每週，2 是隔週 */
  recurr_interval_weeks: number;
  /** 隔週時，其中一次有晤談的日期（YYYY-MM-DD），由它推算其他次 */
  recurr_anchor_date: string | null;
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
  /** 紀錄標籤，寫法同個案標籤：#睡眠 #家庭 */
  session_tags: string | null;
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
