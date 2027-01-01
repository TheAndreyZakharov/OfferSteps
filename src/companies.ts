import {effectiveScope,scopeKey} from './resume-scope'
import { t, language } from './locale'
import { noteEditor, renderNote } from './markdown'
import {invoke} from '@tauri-apps/api/core'

type Company={name:string,count:number,active:number,rating:number|null,average:number|null}
type Profile={
  notes:string,rating:number|null,jobs:[number,string,string,string,boolean][],
  history:[number,number,string,string][]
}

function make<K extends keyof HTMLElementTagNameMap>(tag:K,text=''){
  const el=document.createElement(tag)
  el.textContent=text
  return el
}

export function companies(events:Record<string,string>,open:(id:number)=>Promise<void>){
  const root=make('div')
  root.className='directory'
  let current:string|null=null,revision=0,offset=0,timer=0
  const search=make('input')
  search.type='search'
  search.placeholder=t("Найти компанию")
  search.ariaLabel=search.placeholder
  search.oninput=()=>{
    clearTimeout(timer)
    offset=0
    timer=window.setTimeout(()=>void refresh(),150)
  }
  const content=make('div')
  root.append(search,content)
  let previousScope=''
  async function refresh(){
    const key=scopeKey(effectiveScope('companies'));if(key!==previousScope){previousScope=key;offset=0;current=null}
    const seq=++revision
    search.hidden=current!==null
    content.replaceChildren()
    try{
      if(current!==null){
        await show(current,seq)
        return
      }
      const records=await invoke<Company[]>('companies',{scope:effectiveScope('companies'),search:search.value,offset})
      if(seq!==revision)return
      if(!records.length&&offset){offset-=50;return void refresh()}
      if(!records.length)content.append(make('p',search.value?t("Компании не найдены"):t("Компании появятся после добавления вакансий")))
      for(const c of records.slice(0,50)){
        const row=make('button')
        row.className='company'
        row.append(make('b',c.name),make('small',`${t("Вакансий ·")} `+c.count+`   ${t("В архиве ·")} `+(c.count-c.active)))
        if(c.rating)row.append(make('span','★ '+c.rating))
        else if(c.average)row.append(make('span',`${t("Средняя ★")} `+c.average.toLocaleString(language,{maximumFractionDigits:1})))
        row.onclick=()=>{current=c.name;void refresh()}
        content.append(row)
      }
      if(offset||records.length>50){
        const footer=make('footer')
        const prev=make('button',t("Назад")),next=make('button',t("Далее"))
        prev.disabled=!offset
        next.disabled=records.length<=50
        prev.onclick=()=>{offset-=50;void refresh()}
        next.onclick=()=>{offset+=50;void refresh()}
        footer.append(prev,next)
        content.append(footer)
      }
    }catch{
      if(seq===revision){
        current=null
        search.hidden=false
        content.append(make('p',t("Не удалось открыть список. Обновите поиск.")))
      }
    }
  }
  async function show(name:string,seq:number){
    const load=(offset:number)=>invoke<Profile>('company_profile',{scope:effectiveScope('companies'),name,offset})
    const data=await load(0)
    if(seq!==revision)return
    const back=make('button',t("← Все компании"))
    back.onclick=()=>{current=null;void refresh()}
    const header=make('header')
    const edit=make('button',t("Заметки и оценка"))
    header.append(make('h2',name+(data.rating?' · ★ '+data.rating:'')),edit)
    const dialog=make('dialog')
    dialog.setAttribute('aria-labelledby','company-editor-title')
    dialog.innerHTML=`<h2 id="company-editor-title">${t("О компании")}</h2>
      <label>${t("Оценка компании")}<select><option value="">${t("Без оценки")}</option></select></label>
      <label>${t("Заметки о компании")}<textarea rows="7"></textarea></label>
      <p role="status"></p>
      <footer><button>${t("Отмена")}</button><button class="primary">${t("Сохранить")}</button></footer>`
    const rating=dialog.querySelector('select')!
    const notes=dialog.querySelector('textarea')!
    const resetPreview=noteEditor(notes)
    const [cancel,save]=dialog.querySelectorAll('button')
    for(let i=1;i<=5;i++)rating.add(new Option('★'.repeat(i),String(i)))
    cancel.onclick=()=>dialog.close()
    edit.onclick=()=>{
      resetPreview()
      rating.value=String(data.rating??'')
      notes.value=data.notes
      dialog.showModal()
    }
    save.onclick=async()=>{
      save.disabled=true
      try{
        await invoke('save_company',{name,notes:notes.value,rating:rating.value?Number(rating.value):null})
        dialog.close()
        if(!data.jobs.length&&!notes.value.trim()&&!rating.value)current=null
        await refresh()
      }catch{dialog.querySelector('p')!.textContent=t("Не удалось сохранить заметки")}
      finally{save.disabled=false}
    }
    const summary=renderNote(data.notes)
    const jobs=make('div'),history=make('div')
    const more=make('button',t("Показать ещё"))
    const render=(p:Profile)=>{
      for(const [id,role,status,recruiter,archived] of p.jobs.slice(0,50)){
        const link=make('button',role+' · '+events[status]+(archived?` ${t("· Архив")}`:''))
        if(recruiter)link.append(make('small',recruiter))
        link.onclick=()=>void open(id)
        jobs.append(link)
      }
      for(const [id,time,role,status] of p.history.slice(0,50)){
        const link=make('button',role+' · '+events[status])
        link.prepend(make('time',new Date(time*1000).toLocaleString(language)))
        link.onclick=()=>void open(id)
        history.append(link)
      }
      more.hidden=p.jobs.length<=50&&p.history.length<=50
    }
    let index=0
    more.onclick=async()=>{
      more.disabled=true
      try{
        render(await load(index+50))
        index+=50
      }catch{more.textContent=t("Повторить загрузку")}
      finally{more.disabled=false}
    }
    render(data)
    if(!data.jobs.length)jobs.append(t("Нет вакансий"))
    if(!data.history.length)history.append(t("Нет событий"))
    content.append(back,header,dialog,summary,make('h3',t("Вакансии и контакты")),jobs,make('h3',t("История статусов")),history,more)
  }
  return {root,refresh}
}
