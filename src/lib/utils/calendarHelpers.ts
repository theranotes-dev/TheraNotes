// 檔案路徑: src/lib/utils/calendarHelpers.ts

import type {
  CalendarAdjustmentsData,
  WeekInfo,
  CalendarAdjustment,
  Appointment
} from '#lib/types.ts';
import { invoke } from '@tauri-apps/api/core';
import { schedulePreferences } from '#lib/preferences.svelte.ts';

const ADJUSTABLE_WEEKS_AHEAD = 4; // 未來可調整週數
const CLEANUP_MONTHS = 2; // 清理 2 個月前的資料

/**
 * 取得 ISO 週次編號（週一為第一天）
 */
export function getWeekKey(date: Date): string {
  const d = new Date(date);
  d.setHours(0, 0, 0, 0);

  // 將日期調整到該週的週四（ISO 週次定義）
  // getDay() 返回 0(週日) 到 6(週六)
  // 我們需要將週一視為第一天，所以：
  // 週一(1) -> 差0天, 週二(2) -> 差-1天, ..., 週日(0) -> 差-6天
  const dayOfWeek = d.getDay();
  const diff = dayOfWeek === 0 ? -6 : 1 - dayOfWeek; // 週日往前推6天到週一，其他往前推到週一
  d.setDate(d.getDate() + diff + 3); // 先到週一，再加3天到週四

  const yearStart = new Date(d.getFullYear(), 0, 1);
  const weekNumber = Math.ceil(((d.getTime() - yearStart.getTime()) / 86400000 + 1) / 7);
  return `${d.getFullYear()}-W${weekNumber.toString().padStart(2, '0')}`;
}

/**
 * 取得週次資訊
 */
export function getWeekInfo(date: Date): WeekInfo {
  const weekKey = getWeekKey(date);
  const [yearStr, weekStr] = weekKey.split('-W');
  const year = parseInt(yearStr);
  const weekNumber = parseInt(weekStr);

  // 計算該週的開始日期（週一）
  const jan4 = new Date(year, 0, 4);
  const jan4Day = jan4.getDay() || 7;
  const monday = new Date(jan4);
  monday.setDate(jan4.getDate() - jan4Day + 1 + (weekNumber - 1) * 7);

  const startDate = new Date(monday);
  const endDate = new Date(monday);
  endDate.setDate(endDate.getDate() + 6);

  // 判斷是否為當前週
  const now = new Date();
  const currentWeekKey = getWeekKey(now);
  const isCurrentWeek = weekKey === currentWeekKey;

  // 允許調整所有週次（已移除時間限制）
  const isAdjustable = true;

  // 判斷是否已過去
  const isPast = endDate < now;

  return {
    weekKey,
    weekNumber,
    year,
    startDate,
    endDate,
    isCurrentWeek,
    isAdjustable,
    isPast
  };
}

/**
 * 格式化日期為 MM/DD 格式
 */
export function formatDateShort(date: Date): string {
  const month = (date.getMonth() + 1).toString().padStart(2, '0');
  const day = date.getDate().toString().padStart(2, '0');
  return `${month}/${day}`;
}

/**
 * 格式化日期為 YYYY-MM-DD 格式（使用本地時間，避免時區問題）
 */
function formatDateToYYYYMMDD(date: Date): string {
  const year = date.getFullYear();
  const month = (date.getMonth() + 1).toString().padStart(2, '0');
  const day = date.getDate().toString().padStart(2, '0');
  return `${year}-${month}-${day}`;
}

/**
 * 根據週次開始日期和星期幾計算實際日期（避免時區問題）
 * @param mondayDate 週一的日期（Date 物件）
 * @param dayOfWeek 星期幾（1=週一, 7=週日）
 * @returns YYYY-MM-DD 格式的日期字串
 */
export function getDateOfWeekDay(mondayDate: Date, dayOfWeek: number): string {
  // 使用本地時間計算，避免時區問題
  const year = mondayDate.getFullYear();
  const month = mondayDate.getMonth();
  const day = mondayDate.getDate();

  const targetDate = new Date(year, month, day + (dayOfWeek - 1));

  const targetYear = targetDate.getFullYear();
  const targetMonth = (targetDate.getMonth() + 1).toString().padStart(2, '0');
  const targetDay = targetDate.getDate().toString().padStart(2, '0');

  console.log(
    `[getDateOfWeekDay] mondayDate: ${mondayDate.toISOString()}, dayOfWeek: ${dayOfWeek}, result: ${targetYear}-${targetMonth}-${targetDay}`
  );

  return `${targetYear}-${targetMonth}-${targetDay}`;
}

/**
 * 計算結束時間
 */
export function getEndTime(
  startTime: string,
  durationMinutes: number = schedulePreferences.sessionMinutes
): string {
  const [hours, minutes] = startTime.split(':').map(Number);
  const totalMinutes = hours * 60 + minutes + durationMinutes;
  const endHours = Math.floor(totalMinutes / 60) % 24;
  const endMinutes = totalMinutes % 60;
  return `${endHours.toString().padStart(2, '0')}:${endMinutes.toString().padStart(2, '0')}`;
}

/**
 * 取得特定週次的調整（從資料庫載入）
 */
export async function getWeekAdjustments(
  weekKey: string
): Promise<{ [caseId: string]: CalendarAdjustment }> {
  try {
    // 從週次 key 解析日期範圍
    const weekInfo = getWeekInfoFromKey(weekKey);
    // 使用本地日期格式化，避免時區問題
    const startDate = formatDateToYYYYMMDD(weekInfo.startDate);
    const endDate = formatDateToYYYYMMDD(weekInfo.endDate);

    // 從資料庫載入預約
    const appointments = await getAppointmentsByDateRange(startDate, endDate);

    // 將預約轉換為 CalendarAdjustment 格式
    const adjustments: { [caseId: string]: CalendarAdjustment } = {};

    for (const appointment of appointments) {
      // 使用本地時間解析日期，避免時區問題
      const [year, month, day] = appointment.appointment_date.split('-').map(Number);
      const appointmentDate = new Date(year, month - 1, day);
      const jsDay = appointmentDate.getDay(); // 0=週日, 1=週一, ..., 6=週六
      const dayOfWeek = jsDay === 0 ? 7 : jsDay; // 轉為 1=週一, ..., 7=週日

      if (appointment.status === 'cancelled') {
        // 取消狀態視為請假
        adjustments[appointment.case_id.toString()] = {
          type: 'leave',
          originalDay: dayOfWeek,
          originalTime: appointment.appointment_time,
          duration: appointment.duration
        };
      } else if (appointment.status === 'scheduled') {
        // 排定狀態視為調整時間或新增時間
        // 從備註中提取原始時間資訊（如果有）
        const adjustMatch = appointment.notes?.match(/從週(\d+) (\d{2}:\d{2})/);
        if (adjustMatch && appointment.is_from_recurring) {
          // 固定時間個案的調整（is_from_recurring = true）
          adjustments[appointment.case_id.toString()] = {
            type: 'reschedule',
            originalDay: parseInt(adjustMatch[1]),
            originalTime: adjustMatch[2],
            newDay: dayOfWeek,
            newTime: appointment.appointment_time,
            duration: appointment.duration
          };
        } else if (!appointment.is_from_recurring) {
          // 不固定時間個案的排定（is_from_recurring = false）
          adjustments[appointment.case_id.toString()] = {
            type: 'reschedule',
            originalDay: dayOfWeek, // 使用相同的 day，表示這是新排定的時間
            originalTime: appointment.appointment_time,
            newDay: dayOfWeek,
            newTime: appointment.appointment_time,
            duration: appointment.duration
          };
        }
      }
    }

    return adjustments;
  } catch (e) {
    console.error('取得週次調整失敗:', e);
    return {};
  }
}

/**
 * 從 weekKey 取得週次資訊
 */
function getWeekInfoFromKey(weekKey: string): WeekInfo {
  const [yearStr, weekStr] = weekKey.split('-W');
  const year = parseInt(yearStr);
  const weekNumber = parseInt(weekStr);

  // 計算該週的開始日期（週一）
  const jan4 = new Date(year, 0, 4);
  const jan4Day = jan4.getDay() || 7;
  const monday = new Date(jan4);
  monday.setDate(jan4.getDate() - jan4Day + 1 + (weekNumber - 1) * 7);

  const startDate = new Date(monday);
  const endDate = new Date(monday);
  endDate.setDate(endDate.getDate() + 6);

  // 判斷是否為當前週
  const now = new Date();
  const currentWeekKey = getWeekKey(now);
  const isCurrentWeek = weekKey === currentWeekKey;

  // 允許調整所有週次（已移除時間限制）
  const isAdjustable = true;

  // 判斷是否已過去
  const isPast = endDate < now;

  return {
    weekKey,
    weekNumber,
    year,
    startDate,
    endDate,
    isCurrentWeek,
    isAdjustable,
    isPast
  };
}

/**
 * 切換到上週
 */
export function getPreviousWeek(currentDate: Date): Date {
  const newDate = new Date(currentDate);
  newDate.setDate(newDate.getDate() - 7);
  return newDate;
}

/**
 * 切換到下週
 */
export function getNextWeek(currentDate: Date): Date {
  const newDate = new Date(currentDate);
  newDate.setDate(newDate.getDate() + 7);
  return newDate;
}

// --- 資料庫預約管理函數 ---

/**
 * 新增預約
 */
export async function addAppointment(
  caseId: number,
  appointmentDate: string,
  appointmentTime: string,
  duration: number = schedulePreferences.sessionMinutes,
  status: 'scheduled' | 'cancelled' | 'completed' = 'scheduled',
  isFromRecurring: boolean = false,
  notes: string | null = null
): Promise<number> {
  try {
    const appointmentId = await invoke<number>('add_appointment', {
      caseId,
      appointmentDate,
      appointmentTime,
      duration,
      status,
      isFromRecurring,
      notes
    });
    return appointmentId;
  } catch (e) {
    console.error('新增預約失敗:', e);
    throw e;
  }
}

/**
 * 查詢日期範圍內的預約
 */
export async function getAppointmentsByDateRange(
  startDate: string,
  endDate: string
): Promise<Appointment[]> {
  try {
    const appointments = await invoke<Appointment[]>('list_appointments_by_date_range', {
      startDate,
      endDate
    });
    return appointments;
  } catch (e) {
    console.error('查詢預約失敗:', e);
    return [];
  }
}

/**
 * 查詢特定週次的預約
 */
export async function getWeekAppointments(weekKey: string): Promise<Appointment[]> {
  try {
    const weekInfo = getWeekInfo(new Date(weekKey));
    const startDate = weekInfo.startDate.toISOString().split('T')[0];
    const endDate = weekInfo.endDate.toISOString().split('T')[0];
    return await getAppointmentsByDateRange(startDate, endDate);
  } catch (e) {
    console.error('查詢週次預約失敗:', e);
    return [];
  }
}

/**
 * 查詢特定個案的所有預約
 */
export async function getCaseAppointments(caseId: number): Promise<Appointment[]> {
  try {
    const appointments = await invoke<Appointment[]>('get_case_appointments', {
      caseId
    });
    return appointments;
  } catch (e) {
    console.error('查詢個案預約失敗:', e);
    return [];
  }
}

/**
 * 更新預約
 */
export async function updateAppointment(
  appointmentId: number,
  appointmentDate: string,
  appointmentTime: string,
  duration: number,
  status: 'scheduled' | 'cancelled' | 'completed',
  notes: string | null = null
): Promise<void> {
  try {
    // 後端期望一個完整的 Appointment 物件作為 appointment_data 參數
    await invoke('update_appointment', {
      appointmentData: {
        id: appointmentId,
        case_id: 0, // 後端不使用這個欄位來更新，但需要提供
        appointment_date: appointmentDate,
        appointment_time: appointmentTime,
        duration,
        status,
        is_from_recurring: 0, // 後端不使用這個欄位來更新
        notes,
        created_at: '', // 後端不使用這個欄位來更新
        updated_at: '' // 後端會自動設定
      }
    });
  } catch (e) {
    console.error('更新預約失敗:', e);
    throw e;
  }
}

/**
 * 刪除預約
 */
export async function deleteAppointment(appointmentId: number): Promise<void> {
  try {
    await invoke('delete_appointment', {
      id: appointmentId
    });
  } catch (e) {
    console.error('刪除預約失敗:', e);
    throw e;
  }
}
