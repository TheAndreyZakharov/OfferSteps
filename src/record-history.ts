import {invoke} from '@tauri-apps/api/core'
import {language,t} from './locale'

/** Fetch only when expanded; keep a single page of history in the DOM. */
export function recordHistory(root:HTMLDetailsElement,events:Record<string,string>){
  const list=root.querySelector('ol')!
  const pager=document.createElement('div')
  const previous=document.createElement('button'),next=document.createElement('button')
  previous.type=next.type='button';previous.textContent=t('Назад');next.textContent=t('Далее')
  pager.className='history-pages';pager.append(previous,next);root.append(pager)
  let current:number|null=null,offset=0,generation=0,loaded=false
  async function retrieve(){
    const seq=++generation
    previous.disabled=next.disabled=true
    list.setAttribute('aria-busy','true')
    try{
      const records=await invoke<[number,string][]>('history',{id:current,offset})
      if(seq!==generation)return
      list.replaceChildren(...records.slice(0,100).map(([timestamp,status])=>{
        const li=document.createElement('li')
        li.textContent=new Date(timestamp*1000).toLocaleString(language)+' · '+(Object.hasOwn(events,status)?events[status]:status)
        return li
      }))
      loaded=true
      list.start=offset+1
      pager.hidden=offset===0&&records.length<=100
      previous.disabled=!offset;next.disabled=records.length<=100
    }catch{
      if(seq!==generation)return
      const retry=document.createElement('button');retry.type='button';retry.textContent=t('Повторить')
      retry.onclick=()=>void retrieve();list.replaceChildren(t('Ошибка загрузки истории'),' ',retry)
      pager.hidden=true
    }finally{if(seq===generation)list.removeAttribute('aria-busy')}
  }
  previous.onclick=()=>{offset=Math.max(0,offset-100);void retrieve()}
  next.onclick=()=>{offset+=100;void retrieve()}
  root.ontoggle=()=>{if(root.open&&current&&!loaded)void retrieve()}
  return (id:number|null)=>{
    ++generation;current=id;offset=0;loaded=false;root.hidden=!id;root.open=false
    list.replaceChildren();pager.hidden=true
  }
}
