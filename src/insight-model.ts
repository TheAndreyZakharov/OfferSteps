import { language } from './locale'

export const tr = (ru: string, en: string) => language === 'ru' ? ru : en
export const number = (x: number | null) => x === null ? '—' : x.toLocaleString(language, { maximumFractionDigits: 1 })
export const percent = (a: number, b: number) => {
  if(!b)return '—'
  const share=a/b,format=(n:number)=>n.toLocaleString(language,{style:'percent',maximumFractionDigits:1})
  return share>0&&share<.0005?'< '+format(.001):share<1&&share>=.9995?'> '+format(.999):format(share)
}
export type Summary = {
  submitted:number; offers:number; replyN:number; replyMean:number|null; replyMedian:number|null; offerN:number; offerMean:number|null;
  meanStages:number|null; completedInterviews:number; interviewN:number; interviewMean:number|null; interviewSum:number|null
}
export type Report = {
  summary:Summary; milestones:number[]; adjacent:number[]; sources:[string,number,number,number][];resumes:[string,number,number,number][];outcomes:[string,number][]; trend:[string,number,number][]; days:[string,number][]; waits:[string,number][];
  flow:[string,string,number][]; stages:[string,number,number,number,number,number,number|null,number,number|null,number,number][];
  paths:[string,string,number,number][]; salary:[string,string,number,number][]; ratings:[string,number,number][];
  scatter:[number,number,number][]; reasons:[string,string,number][]; questions:[string,number][]
}
export type Facet = { kind:string;key?:string;extra?:string }
export type Inspect = (title:string, facet:Facet)=>void
export type Filters = Record<string,string|number>
export function el<K extends keyof HTMLElementTagNameMap>(tag:K, text='') {
  const node=document.createElement(tag)
  if(text)node.textContent=text
  return node
}
export function btn(text:string, action:()=>void) {
  const node=el('button',text)
  node.type='button';node.onclick=action
  return node
}
export const statusName = (key:string) => {
  const labels:Record<string,string>={
  saved:tr('Сохранена','Saved'), applied:tr('Отклик','Applied'), review:tr('Рассмотрение','Under review'),
  invited:tr('Приглашение','Invited'), scheduled:tr('Интервью назначено','Scheduled'), interviewed:tr('Интервью пройдено','Interviewed'),
  waiting:tr('Ожидание','Awaiting feedback'), task:tr('Задание','Assignment'), negotiation:tr('Переговоры','Negotiation'),
  offer:tr('Оффер','Offer'),accepted:tr('Оффер принят','Accepted'),declined:tr('Оффер отклонён','Declined'),withdrawn:tr('Отказ кандидата','Candidate withdrawal'),
  rejected:tr('Отказ работодателя','Employer rejection'),silent:tr('Без ответа','No response'),closed:tr('Закрыта','Closed'),
  archived:tr('Архив','Archived'),open:tr('В работе','In progress')
  }
  return Object.hasOwn(labels,key)?labels[key]:key
}
export const dateName = (d:string,month=false)=>new Intl.DateTimeFormat(language,month?{year:'numeric',month:'short',timeZone:'UTC'}:
  {year:'numeric',month:'short',day:'numeric',timeZone:'UTC'}).format(new Date(d+(month?'-01':'')+'T12:00:00Z'))
