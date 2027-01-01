import {effectiveScope,scopeKey} from './resume-scope'
import { t, language } from './locale'
import {invoke} from '@tauri-apps/api/core'

type Activity={application:number,company:string,position:string,time:number,status:string|null,stages:string[]}

export function timeline(labels:Record<string,string>,open:(id:number,steps:boolean)=>Promise<void>){
  let offset=0,revision=0,timer=0
  const root=document.createElement('div')
  root.className='timeline'
  root.innerHTML=`<input type="search" aria-label="${t("Компания или должность")}" placeholder="${t("Компания или должность")}">
    <div></div><footer><button>${t("Новее")}</button><small></small><button>${t("Раньше")}</button></footer>`
  const search=root.querySelector('input')!
  const content=root.querySelector('div')!
  const footer=root.querySelector('footer')!
  const [prev,next]=footer.querySelectorAll('button')
  search.oninput=()=>{
    clearTimeout(timer)
    timer=window.setTimeout(()=>{offset=0;void refresh()},160)
  }
  prev.onclick=()=>{offset-=50;void refresh()}
  next.onclick=()=>{offset+=50;void refresh()}
  let previousScope=''
  async function refresh(){
    const key=scopeKey(effectiveScope('timeline'));if(key!==previousScope){previousScope=key;offset=0;content.replaceChildren()}
    const seq=++revision
    footer.hidden=true
    try{
      const rows=await invoke<Activity[]>('timeline',{scope:effectiveScope('timeline'),query:search.value,offset})
      if(seq!==revision)return
      content.replaceChildren()
      if(!rows.length&&offset){offset-=50;void refresh();return}
      if(!rows.length)content.textContent=t("Событий не найдено")
      let last=''
      for(const event of rows.slice(0,50)){
        const when=new Date(event.time*1000)
        const date=when.toLocaleDateString(language,{year:'numeric',month:'long',day:'numeric'})
        if(date!==last){
          const day=document.createElement('h3')
          day.textContent=date
          content.append(day)
          last=date
        }
        const button=document.createElement('button')
        const time=document.createElement('time')
        time.textContent=when.toLocaleTimeString(language,{hour:'2-digit',minute:'2-digit'})
        const text=document.createElement('div')
        const detail=document.createElement('small')
        text.textContent=event.company+' · '+event.position
        detail.textContent=event.status?labels[event.status]:event.stages.length?`${t("Изменения этапов ·")} `+event.stages.join(', '):t("Изменён порядок этапов")
        text.append(detail)
        button.append(time,text)
        button.onclick=()=>void open(event.application,!event.status)
        content.append(button)
      }
      footer.hidden=!offset&&rows.length<=50
      prev.disabled=!offset
      next.disabled=rows.length<=50
      footer.querySelector('small')!.textContent=`${t("Страница")} `+(offset/50+1)
    }catch{if(seq===revision)content.textContent=t("Не удалось загрузить историю")}
  }
  return {root,refresh}
}
