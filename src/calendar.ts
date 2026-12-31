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
    if(mode==='month'){
      const month=focus.getMonth()+n
      const day=Math.min(focus.getDate(),new Date(focus.getFullYear(),month+1,0).getDate())
      focus=new Date(focus.getFullYear(),month,day)
    }else focus=shift(focus,n*(mode==='week'?7:1))
    void refresh()
  }
  buttons[0].onclick=()=>navigate(-1)
  buttons[1].onclick=()=>{focus=new Date();void refresh()}
  buttons[2].onclick=()=>navigate(1)
  select.onchange=()=>{mode=select.value as Mode;void refresh()}

  async function refresh(){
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
    try{
      entries=await invoke<Entry[]>('schedule',{start:localDate(start),end:localDate(end)})
    }catch{
      if(seq===revision)agenda.textContent=t("Не удалось загрузить расписание")
      return
    }
    if(seq!==revision)return
    const grouped=new Map<string,Entry[]>()
    for(const item of entries){
      const day=item.scheduled.slice(0,10)
      if(!grouped.has(day))grouped.set(day,[])
      grouped.get(day)!.push(item)
    }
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
        const count=grouped.get(day)?.length??0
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
    const selected=grouped.get(localDate(focus))??[]
    if(!selected.length)agenda.append(t("Нет запланированных событий"))
    for(const item of selected){
      const event=document.createElement('button')
      const time=document.createElement('time')
      time.textContent=item.state==='deadline'?t("Весь день"):item.scheduled.slice(11,16)
      const info=document.createElement('span')
      info.textContent=[item.name,item.company].filter(Boolean).join(' · ')
      const subtitle=document.createElement('small')
      const state=({reminder:t("Напоминание"),passed:t("Пройден"),failed:t("Не пройден"),scheduled:t("Назначен"),pending:t("В планах")} as Record<string,string>)[item.state]
      subtitle.textContent=[item.position,state,item.minutes?item.minutes+` ${t("мин")}`:''].filter(Boolean).join(' · ')
      info.append(subtitle)
      event.append(time,info)
      event.onclick=()=>item.state==='reminder'?reminder(item.id):void open(item.id,item.state!=='deadline')
      agenda.append(event)
    }
  }
  return {root,refresh}
}
