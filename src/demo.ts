import {invoke} from '@tauri-apps/api/core'
import {language} from './locale'

const c=language==='ru'?{
  badge:'Учебная среда DEV',detail:'Отдельная база данных',title:'Вы в демоверсии OfferSteps',
  body:'Эта версия создаёт синтетические примеры в отдельной базе. Ваши основные записи не меняются. Системные уведомления отключены.',
  reports:'Открыть аналитику',export:'Выгрузить примеры',allExport:'Выгрузка данных…'
}:{
  badge:'DEV demo environment',detail:'Separate database',title:'Welcome to OfferSteps DEV',
  body:'This edition starts with synthetic examples in a separate database. It does not change your main records. System notifications are disabled.',
  reports:'Explore analytics',export:'Export sample data',allExport:'Data export…'
}
export const exportLabel=c.allExport

/** Only the native mode query establishes whether this process is the isolated
 * demo build. Web storage and URL parameters cannot activate the indicator. */
export async function isDemo(){
  try{return await invoke<string>('app_mode')==='demo'}catch{return false}
}

export function demoBadge(root:HTMLElement){
  root.hidden=false
  root.setAttribute('aria-label',c.badge+' · '+c.detail)
  root.title=c.badge+' · '+c.detail
  const badge=document.createElement('b'),detail=document.createElement('span')
  badge.textContent='DEV';detail.textContent=c.detail
  root.replaceChildren(badge,detail)
}

export function demoWelcome(reports:()=>void,exportData:()=>void){
  const root=document.createElement('div')
  root.className='demo-welcome'
  const intro=document.createElement('div')
  const title=document.createElement('h2')
  title.textContent=c.title
  const message=document.createElement('p')
  message.textContent=c.body
  intro.append(title,message)
  const actions=document.createElement('div')
  actions.className='demo-actions'
  const report=document.createElement('button'),save=document.createElement('button')
  report.type=save.type='button';report.className='primary'
  report.textContent=c.reports;save.textContent=c.export
  report.onclick=reports;save.onclick=exportData
  actions.append(report,save)
  root.append(intro,actions)
  return root
}
