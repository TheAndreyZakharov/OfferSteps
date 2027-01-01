import { t, language } from './locale'
export type Details = Record<string, string | number | null>
type Field = [string, string, string?]
const groups: [string, Field[]][] = [
  [t("О вакансии"), [
    ['grade',t("Грейд")], ['source',t("Источник")], ['url',t("Ссылка на вакансию"),'url'],
    ['tags',language==='en'?'Tags (comma-separated)':'Теги (через запятую)'], ['work_mode',t("Формат работы")], ['location',t("Местоположение")],
    ['description',t("Описание"),'textarea']
  ]],
  [t("Отклик и контакты"), [
    ['applied_on',t("Дата отклика"),'date'], ['resume',language==='ru'?'Прежняя метка резюме (текст)':'Legacy résumé label (text)'],
    ['last_contact',t("Последний контакт"),'date'], ['recruiter',t("Контакты рекрутера"),'textarea']
  ]],
  [t("Зарплата в месяц"), [
    ['salary_min',t("От"),'number'], ['salary_max',t("До"),'number'],
    ['expected',t("Ожидания"),'number'], ['currency',t("Валюта")]
  ]],
  [t("Оценки и результат"), [
    ['rating',t("Вакансия · 1–5"),'rating'], ['company_rating',t("Компания · 1–5"),'rating'],
    ['outcome',t("Результат")], ['reason',t("Причина отказа"),'textarea']
  ]]
]
export function detailsEditor(root: HTMLElement) {
  const fields = new Map<string, HTMLInputElement | HTMLTextAreaElement>()
  for (const [title, inputs] of groups) {
    const group = document.createElement('details')
    const summary = document.createElement('summary')
    summary.textContent = title
    const grid = document.createElement('div')
    group.append(summary, grid)
    root.append(group)
    for (const [key, caption, type = 'text'] of inputs) {
      const label = document.createElement('label')
      label.textContent = caption
      const input = document.createElement(type === 'textarea' ? 'textarea' : 'input')
      if (input instanceof HTMLInputElement) {
        input.type = type === 'rating' ? 'number' : type
        input.min = type === 'rating' ? '1' : '0'
        if (input.type === 'number') input.max = type === 'rating' ? '5' : '999999999999'
      }
      if (type === 'textarea' || type === 'url') label.className = 'wide'
      input.name = key
      input.oninvalid = () => { group.open = true }
      label.append(input)
      grid.append(label)
      fields.set(key,input)
    }
  }
  const min = fields.get('salary_min') as HTMLInputElement
  const max = fields.get('salary_max') as HTMLInputElement
  const validate = () => max.setCustomValidity(
    min.valueAsNumber > max.valueAsNumber ? t("Верхняя граница ниже нижней") : ''
  )
  min.oninput = max.oninput = validate
  return {
    reset(data: Details) {
      root.querySelectorAll('details').forEach(group => group.open = false)
      fields.forEach((input,key) => input.value = String(data[key] ?? ''))
      validate()
    },
    read(): Details {
      const values: Details = {}
      fields.forEach((input,key) => {
        values[key] = input.type === 'number' ? (input.value ? Number(input.value) : null) : input.value
      })
      return values
    }
  }
}
