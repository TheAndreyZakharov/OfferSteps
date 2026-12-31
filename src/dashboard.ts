import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'

type Dashboard={
  active:number, offers:number, awaiting:number,
  activity:[string,number][],
  upcoming:{id:number,scheduled:string,state:string,name:string,company:string,position:string}[],
  recent:[number,string,string,string,number][]
}

export async function dashboard(events:Record<string,string>,open:(id:number,steps?:boolean)=>Promise<void>,day:(date:string)=>void,reminder:(id:number)=>void){
  const data=await invoke<Dashboard>('dashboard')
  const root=document.createElement('div')
  root.className='dashboard'
  root.innerHTML=`
    <div class="outcomes"></div>
    <header><h2>${t("Отклики за 14 дней")}</h2><b></b></header>
    <div class="activity"></div>
    <div class="columns">
      <div><h3>${t("Ближайшие события")}</h3></div>
      <div><h3>${t("Последние статусы")}</h3></div>
    </div>`
  for(const [label,value] of Object.entries({[t("Активные процессы")]:data.active,[t("Ожидание ответа")]:data.awaiting,[t("Офферы на рассмотрении")]:data.offers})){
    const tile=document.createElement('span')
    const num=document.createElement('b')
    num.textContent=String(value)
    tile.append(num,label)
    root.querySelector('.outcomes')!.append(tile)
  }
  const total=data.activity.reduce((sum,[,n])=>sum+n,0)
  const max=Math.max(1,...data.activity.map(([,n])=>n))
  root.querySelector('header b')!.textContent=`${t("Всего ·")} `+total
  for(const [date,count] of data.activity){
    const btn=document.createElement('button')
    const label=new Date(date+'T12:00').toLocaleDateString(language,{day:'numeric',month:'long'})
    btn.title=label+' · '+count
    btn.ariaLabel=btn.title
    const bar=document.createElement('i')
    bar.style.height=(count*85/max+2)+'px'
    btn.append(String(count),bar,date.slice(-2))
    btn.onclick=()=>day(date)
    root.querySelector('.activity')!.append(btn)
  }
  const [upcoming,recent]=root.querySelectorAll('.columns>div')
  const link=(id:number,title:string,subtitle:string,time:Date,steps:boolean,allDay=false)=>{
    const btn=document.createElement('button')
    const text=document.createElement('small')
    text.textContent=subtitle
    const when=document.createElement('time')
    when.textContent=time.toLocaleString(language,{day:'numeric',month:'short',hour:allDay?undefined:'2-digit',minute:allDay?undefined:'2-digit'})
    btn.append(when,title,text)
    btn.onclick=()=>void open(id,steps)
    return btn
  }
  for(const event of data.upcoming){
    const deadline=event.state==='deadline'
    const btn=link(event.id,[event.company,event.name].filter(Boolean).join(' · '),event.position||t("Напоминание"),
      new Date(event.scheduled+(deadline?'T12:00':'')),!deadline,deadline)
    if(event.state==='reminder')btn.onclick=()=>reminder(event.id)
    upcoming.append(btn)
  }
  for(const [id,company,position,key,time] of data.recent){
    recent.append(link(id,company+' · '+events[key],position,new Date(time*1000),false))
  }
  if(!data.upcoming.length)upcoming.append(t("Нет ближайших событий"))
  if(!data.recent.length)recent.append(t("Пока нет изменений"))
  return root
}
