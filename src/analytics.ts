import { invoke } from '@tauri-apps/api/core'

const labels = {
  total: 'Всего вакансий', applied: 'Отклик отправлен', invited: 'Получено приглашение',
  interviews: 'Пройдено интервью', offers: 'Получен оффер', accepted: 'Оффер принят',
  rejected: 'Отказ работодателя', withdrawn: 'Отказ кандидата', silent: 'Нет ответа'
}

export async function analytics() {
  const data = await invoke<Record<keyof typeof labels, number>>('metrics')
  const view = document.createElement('div')
  view.className = 'metrics'
  view.innerHTML = `<h2>За всё время</h2>
    <p>Каждая вакансия учитывается один раз в каждом отмеченном этапе, включая архив. Пропущенные этапы не учитываются.</p>`
  for (const key of Object.keys(labels) as (keyof typeof labels)[]) {
    if (key === 'rejected') view.insertAdjacentHTML('beforeend','<h2>Текущие статусы</h2><p>Без архивных вакансий</p>')
    const row = document.createElement('div')
    const bar = document.createElement('progress')
    bar.max = data.total || 1
    bar.value = data[key]
    bar.ariaLabel = labels[key]
    const count = document.createElement('b')
    count.textContent = data[key].toLocaleString()
    row.append(labels[key], bar, count)
    view.append(row)
  }
  return view
}
