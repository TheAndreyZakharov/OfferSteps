import {effectiveScope,scopeKey} from './resume-scope'
import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'

type Entry = {
  id:number, company:string, position:string, name:string,
  scheduled:string, minutes:number|null, state:string
}
type Mode = 'month'|'week'|'day'
const localDate = (date:Date) => [date.getFullYear(),String(date.getMonth()+1).padStart(2,'0'),String(date.getDate()).padStart(2,'0')].join('-')
const shift = (date:Date,n:number) => new Date(date.getFullYear(),date.getMonth(),date.getDate()+n)
const format = (date:Date,options:Intl.DateTimeFormatOptions) => date.toLocaleDateString(language,options)
const weekday = (date:Date) => (date.getDay()+6)%7

export function calendar(open:(id:number,steps:boolean)=>Promise<void>,reminder:(id:number)=>void){
  let focus = new Date()
  let mode:Mode='month'
  let revision=0
  let offset=0
  const pageSize=500
  const root=document.createElement('div')
  root.className='calendar'
  root.innerHTML=`
    <header>
      <div><button aria-label="${t("Назад")}">‹</button><button>${t("Сегодня")}</button><button aria-label="${t("Вперёд")}">›</button></div>
      <b aria-live="polite"></b>
      <select aria-label="${t("Период")}"><option value="month">${t("Месяц")}</option><option value="week">${t("Неделя")}</option><option value="day">${t("День")}</option></select>
    </header>
    <div class="dates"></div><div class="agenda"></div>`
  const select=root.querySelector('select')!
  const dates=root.querySelector<HTMLElement>('.dates')!
  const agenda=root.querySelector<HTMLElement>('.agenda')!
  const buttons=root.querySelectorAll('button')
  const navigate=(n:number)=>{
    offset=0
    if(mode==='month'){
      const month=focus.getMonth()+n
      const day=Math.min(focus.getDate(),new Date(focus.getFullYear(),month+1,0).getDate())
      focus=new Date(focus.getFullYear(),month,day)
    }else focus=shift(focus,n*(mode==='week'?7:1))
    void refresh()
  }
  buttons[0].onclick=()=>navigate(-1)
  buttons[1].onclick=()=>{offset=0;focus=new Date();void refresh()}
  buttons[2].onclick=()=>navigate(1)
  select.onchange=()=>{offset=0;mode=select.value as Mode;void refresh()}

  let previousScope=''
  async function refresh(){
    const key=scopeKey(effectiveScope('calendar'));if(key!==previousScope){previousScope=key;offset=0}
    const seq=++revision
    const first=new Date(focus.getFullYear(),focus.getMonth(),1)
    const start=mode==='month'?shift(first,-weekday(first)):mode==='week'?shift(focus,-weekday(focus)):focus
    const days=mode==='month'?42:mode==='week'?7:1
    const end=shift(start,days)
    root.querySelector('b')!.textContent=mode==='week'
      ?[start,shift(end,-1)].map(d=>format(d,{day:'numeric',month:'short'})).join(' – ')
      :format(focus,{day:mode==='day'?'numeric':undefined,month:'long',year:'numeric'})
    dates.replaceChildren()
    agenda.textContent=t("Загрузка…")
    let entries:Entry[]
    let daysWithItems:[string,number][]
    try{
      ;[daysWithItems,entries]=await Promise.all([
        mode==='day' ? Promise.resolve([] as [string,number][]) :
          invoke<[string,number][]>('schedule_days',{scope:effectiveScope('calendar'),start:localDate(start),end:localDate(end)}),
        invoke<Entry[]>('schedule',{scope:effectiveScope('calendar'),start:localDate(focus),end:localDate(shift(focus,1)),offset})
      ])
    }catch{
      if(seq===revision)agenda.textContent=t("Не удалось загрузить расписание")
      return
    }
    if(seq!==revision)return
    const counts=new Map(daysWithItems)
    dates.hidden=mode==='day'
    if(mode!=='day'){
      for(const name of [t("Пн"),t("Вт"),t("Ср"),t("Чт"),t("Пт"),t("Сб"),t("Вс")]){
        const label=document.createElement('span')
        label.textContent=name
        dates.append(label)
      }
      for(let i=0;i<days;i++){
        const date=shift(start,i)
        const day=localDate(date)
        const count=counts.get(day)??0
        const btn=document.createElement('button')
        btn.textContent=String(date.getDate())
        btn.ariaLabel=day+` ${t("· событий")} `+count
        btn.ariaPressed=String(day===localDate(focus))
        if(day===localDate(new Date()))btn.setAttribute('aria-current','date')
        if(mode==='month'&&date.getMonth()!==focus.getMonth())btn.className='other'
        if(count){
          const marker=document.createElement('sup')
          marker.textContent=String(count)
          btn.append(marker)
        }
        btn.onclick=()=>{
          offset=0
          focus=date
          void refresh()
        }
        dates.append(btn)
      }
    }
    agenda.replaceChildren()
    const title=document.createElement('h3')
    title.textContent=format(focus,{weekday:'long',day:'numeric',month:'long'})
    agenda.append(title)
    const selected=entries.slice(0,pageSize)
    if(!selected.length)agenda.append(t("Нет запланированных событий"))
    for(const item of selected){
      const event=document.createElement('button')
      const time=document.createElement('time')
      time.textContent=item.state==='deadline'?t("Весь день"):item.scheduled.slice(11,16)
      const info=document.createElement('span')
      const title=item.state==='deadline'?t('Ответить на оффер'):item.name
      info.textContent=[title,item.company].filter(Boolean).join(' · ')
      const subtitle=document.createElement('small')
      const state=({reminder:t("Напоминание"),passed:t("Пройден"),failed:t("Не пройден"),scheduled:t("Назначен"),pending:t("В планах")} as Record<string,string>)[item.state]
      subtitle.textContent=[item.position,state,item.minutes?item.minutes+` ${t("мин")}`:''].filter(Boolean).join(' · ')
      info.append(subtitle)
      event.append(time,info)
      event.onclick=()=>item.state==='reminder'?reminder(item.id):void open(item.id,item.state!=='deadline')
      agenda.append(event)
    }
    if(offset||entries.length>pageSize){
      const controls=document.createElement('div')
      const previous=document.createElement('button'), next=document.createElement('button')
      previous.textContent=t('← Назад');next.textContent=t('Далее →')
      previous.disabled=offset===0;next.disabled=entries.length<=pageSize
      previous.onclick=()=>{offset=Math.max(0,offset-pageSize);void refresh()}
      next.onclick=()=>{offset+=pageSize;void refresh()}
      controls.append(previous,document.createTextNode(' '+t('Страница')+' '+(offset/pageSize+1)+' '),next)
      agenda.append(controls)
    }
  }
  return {root,refresh}
}
