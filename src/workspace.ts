import { language,t } from './locale'
/** Hand-drawn 20pt outline symbols. The native window owns its traffic lights. */
const paths:Record<string,string>={
  dashboard:'<rect x="2.5" y="3" width="15" height="14" rx="2.5"/><path d="M2.5 8.4h15M8 8.4V17"/>',
  active:'<rect x="2.5" y="5.5" width="15" height="11.5" rx="2"/><path d="M7 5.5V4a1.4 1.4 0 0 1 1.4-1.4h3.2A1.4 1.4 0 0 1 13 4v1.5M2.5 10a21 21 0 0 0 15 0M8.6 10.8h2.8"/>',
  board:'<rect x="2.3" y="3.2" width="15.4" height="13.6" rx="2"/><path d="M7.5 3.2v13.6m5.1-13.6v13.6"/>',
  calendar:'<rect x="2.6" y="4.2" width="14.8" height="13.2" rx="2.4"/><path d="M6.4 2.6v3.5m7.2-3.5v3.5M3 8.7h14m-10.3 3.1h1.1m2.6 0h1.1"/>',
  reminders:'<path d="M8 5h8M8 10h8M8 15h8"/><circle cx="4.1" cy="5" r="1"/><circle cx="4.1" cy="10" r="1"/><circle cx="4.1" cy="15" r="1"/>',
  companies:'<path d="M2.4 17.2h15.2M4.3 17V3.8h8.2V17m.2-9h3.1v9M7.2 6.9h2m-2 3h2m-2 3h2"/>',
  offers:'<path d="m3 5 8.6-1.5 5.6 5.6a1.5 1.5 0 0 1 0 2.1l-6.1 6.1a1.5 1.5 0 0 1-2.1 0l-6-6Z"/><circle cx="7" cy="7.6" r="1"/>',
  timeline:'<path d="M2.8 8a7.4 7.4 0 1 1 .7 5.3M2.4 3.9v4.5H7M10 6v4.4l2.9 1.8"/>',
  archive:'<rect x="2.6" y="3.3" width="14.8" height="4.3" rx="1.2"/><path d="M4 7.6v8.3a1.6 1.6 0 0 0 1.6 1.6h8.8a1.6 1.6 0 0 0 1.6-1.6V7.6M8 11h4"/>',
  analytics:'<path d="M3 16.7h14M5.7 13.6v-3m4.3 3v-6m4.3 6v-10"/>',
  profiles:'<path d="M5 2.5h6.3l4 4v10.2a.8.8 0 0 1-.8.8h-10a.8.8 0 0 1-.8-.8V3.4A.9.9 0 0 1 4.6 2.5Z"/><path d="M11 2.8v4.3h4M6.8 10.2h5.9m-5.9 3h4.1"/>',
  backups:'<ellipse cx="10" cy="5" rx="6.5" ry="2.5"/><path d="M3.5 5v10c0 3.2 13 3.2 13 0V5m-13 5c0 3.2 13 3.2 13 0"/>',
  search:'<circle cx="8.5" cy="8.5" r="5.5"/><path d="m12.7 12.7 4.1 4.1"/>',
  shield:'<path d="m10 2.4 6.2 2.7v4.2c0 3.6-2.2 6.1-6.2 8.4-4-2.3-6.2-4.8-6.2-8.4V5.1Z"/><path d="m7.4 9.6 1.7 1.8 3.5-3.4"/>',
  plus:'<path d="M10 4v12M4 10h12"/>'
}
export function icon(key:string){
  return '<svg class="symbol" aria-hidden="true" focusable="false" viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round">'+paths[key]+'</svg>'
}

export const destinations:Record<string,[title:string,subtitle:string]>={
  dashboard:[t("Обзор"),t("Что происходит в поиске работы прямо сейчас.")],
  active:[t("Вакансии"),t("Ваши отклики, контакты и следующие шаги.")],
  board:[t("Доска"),t("Перемещайте вакансии между этапами отбора.")],
  calendar:[t("Календарь"),t("Собеседования, задачи и сроки в одном расписании.")],
  reminders:[t("Напоминания"),t("Что подготовить, кому написать и когда вернуться к разговору.")],
  companies:[t("Компании"),t("Контакты, заметки и история общения.")],
  offers:[t("Офферы"),t("Сопоставьте условия и выберите предложение.")],
  timeline:[t("История"),t("Как менялись вакансии и этапы отбора.")],
  archive:[t("Архив"),t("Завершённые записи с сохранённой историей.")],
  analytics:[t("Аналитика"),t("Что работает в вашем поиске, от отклика до оффера.")],
  profiles:language==='ru'?['Резюме','PDF-файлы и версии для разных направлений поиска.']:['Résumés','Your PDF library, organized by role and version.'],
  backups:[t("Данные"),t("Резервные копии и перенос данных между устройствами.")],
}
export const groups:[string,string[]][]=[
  [t("Рабочее пространство"),['dashboard','active','board','calendar','reminders']],
  [t("Библиотека"),['profiles','companies','offers','timeline','archive']],
  [t("Инструменты"),['analytics','backups']]
]
export function navigation(){
  return groups.map(([name,ids])=>`<div class="nav-group"><p>${name}</p>${ids.map(id=>`<button type="button" id="${id}" title="${destinations[id][0]}" aria-label="${destinations[id][0]}">${icon(id)}<span>${destinations[id][0]}</span></button>`).join('')}</div>`).join('')
}
