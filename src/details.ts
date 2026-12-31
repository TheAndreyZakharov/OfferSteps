export type Details = Record<string, string | number | null>
type Field = [string, string, string?]
const groups: [string, Field[]][] = [
  ['О вакансии', [
    ['grade','Грейд'], ['source','Источник'], ['url','Ссылка на вакансию','url'],
    ['work_mode','Формат работы'], ['location','Местоположение'],
    ['description','Описание','textarea']
  ]],
  ['Отклик и контакты', [
    ['applied_on','Дата отклика','date'], ['resume','Версия резюме'],
    ['last_contact','Последний контакт','date'], ['recruiter','Контакты рекрутера','textarea']
  ]],
  ['Зарплата в месяц', [
    ['salary_min','От','number'], ['salary_max','До','number'],
    ['expected','Ожидания','number'], ['currency','Валюта']
  ]],
  ['Оценки и результат', [
    ['rating','Вакансия · 1–5','rating'], ['company_rating','Компания · 1–5','rating'],
    ['outcome','Результат'], ['reason','Причина отказа','textarea']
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
    min.valueAsNumber > max.valueAsNumber ? 'Верхняя граница ниже нижней' : ''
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
