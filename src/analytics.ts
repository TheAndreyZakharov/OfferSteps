import { effectiveScope } from './resume-scope'
import { t } from './locale'
import { invoke } from '@tauri-apps/api/core'

const labels = {
  total: t("Всего вакансий"), applied: t("Отклик отправлен"), invited: t("Получено приглашение"),
  interviews: t("Пройдено интервью"), offers: t("Получен оффер"), accepted: t("Оффер принят"),
  rejected: t("Отказ работодателя"), withdrawn: t("Отказ кандидата"), silent: t("Нет ответа")
}

export async function analytics() {
  const data = await invoke<Record<keyof typeof labels, number>>('metrics',{scope:effectiveScope('analytics')})
  const view = document.createElement('div')
  view.className = 'metrics'
  view.innerHTML = `<h2>${t("За всё время")}</h2>
    <p>${t("Каждая вакансия учитывается один раз в каждом отмеченном этапе, включая архив. Пропущенные этапы не учитываются.")}</p>`
  for (const key of Object.keys(labels) as (keyof typeof labels)[]) {
    if (key === 'rejected') view.insertAdjacentHTML('beforeend',`<h2>${t("Текущие статусы")}</h2><p>${t("Без архивных вакансий")}</p>`)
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
