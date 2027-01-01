import {effectiveScope} from './resume-scope'
import "./dashboard.css"
import { chartTooltip } from "./chart-tooltip"
import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'

type Dashboard={
  active:number, offers:number, awaiting:number,
  active_jobs?:[number,string,string,string][],funnel_counts?:number[],
  activity:[string,number][],
  upcoming:{id:number,scheduled:string,state:string,name:string,company:string,position:string}[],
  recent:[number,string,string,string,number][]
}

export async function dashboard(events:Record<string,string>,open:(id:number,steps?:boolean)=>Promise<void>,day:(date:string,step?:number)=>void,reminder:(id:number)=>void,filterStatus?:(key:string)=>void){
  const data=await invoke<Dashboard>('dashboard',{scope:effectiveScope('dashboard')})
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
  const activeList=document.createElement('div')
  activeList.className='active-shortlist'
  const heading=document.createElement('h3')
  heading.textContent=t("Активные процессы");heading.tabIndex=-1;activeList.append(heading)
  for(const [label,value,key] of [[t("Активные процессы"),data.active,'active'],[t("Ожидание ответа"),data.awaiting,'waiting'],[t("Офферы на рассмотрении"),data.offers,'offer']] as const){
    const tile=document.createElement('button')
    tile.onclick=()=>key==='active'?heading.focus():filterStatus?.(key)
    tile.disabled=key==='active'?!data.active_jobs?.length:!filterStatus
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
    btn.ariaLabel=label+' · '+count
    chartTooltip(btn,btn.ariaLabel)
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
    const btn=link(event.id,[event.company,deadline?t('Ответить на оффер'):event.name].filter(Boolean).join(' · '),event.position||t("Напоминание"),
      new Date(event.scheduled+(deadline?'T12:00':'')),!deadline,deadline)
    if(event.state==='reminder')btn.onclick=()=>reminder(event.id)
    upcoming.append(btn)
  }
  for(const [id,company,position,key,time] of data.recent){
    recent.append(link(id,company+' · '+events[key],position,new Date(time*1000),false))
  }
  if(!data.upcoming.length)upcoming.append(t("Нет ближайших событий"))
  if(!data.recent.length)recent.append(t("Пока нет изменений"))
  if(data.active_jobs?.length){
    const group=document.createElement('div')
    group.className='dashboard-bottom'
    for(const [id,company,position,status] of data.active_jobs){
      const job=document.createElement('button')
      const name=document.createElement('b'),info=document.createElement('small')
      name.textContent=company;info.textContent=position+' · '+(events[status]??status)
      job.append(name,info);job.onclick=()=>void open(id);activeList.append(job)
    }
    group.append(activeList);root.append(group)
  }
  if(data.funnel_counts){
    const funnel=document.createElement('div')
    funnel.className='dashboard-funnel'
    const h=document.createElement('h3');h.textContent=t('Воронка откликов')
    funnel.append(h)
    const names=[t('Отклики'),t('Приглашения'),t('Интервью пройдены'),t('Офферы'),t('Офферы приняты')]
    const max=Math.max(...data.funnel_counts,1)
    for(const [i,count] of data.funnel_counts.entries()){
      const row=document.createElement('button'),label=document.createElement('span'),meter=document.createElement('i'),b=document.createElement('b')
      label.textContent=names[i];b.textContent=String(count)
      meter.setAttribute('aria-hidden','true');meter.style.setProperty('--fill',100*count/max+'%')
      row.disabled=!count;row.onclick=()=>day('',i)
      chartTooltip(row,label.textContent+' · '+count)
      row.append(label,meter,b);funnel.append(row)
    }
    let group=root.querySelector('.dashboard-bottom')
    if(!group){group=document.createElement('div');group.className='dashboard-bottom';root.append(group)}
    group.prepend(funnel)
  }
  return root
}
