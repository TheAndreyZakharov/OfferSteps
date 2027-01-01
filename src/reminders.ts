import {effectiveScope,scopeKey} from './resume-scope'
import { t, language } from './locale'
import {invoke} from '@tauri-apps/api/core'
import {listen} from '@tauri-apps/api/event'

type Reminder={
  id:number,application:number|null,title:string,due:string,repeat_days:number,done:boolean,
  company:string|null,origin:string|null
}
const dateString=(d:Date)=>new Date(d.getTime()-d.getTimezoneOffset()*60000).toISOString().slice(0,16)

export function reminders(open:(id:number)=>Promise<void>,navigate:()=>void){
  const root=document.createElement('div')
  root.className='tasks'
  root.innerHTML=`
    <header><select aria-label="${t("Состояние напоминаний")}">
      <option value="active">${t("Предстоящие")}</option><option value="done">${t("Завершённые")}</option>
    </select><button class="primary">${t("＋ Напоминание")}</button></header>
    <p role="status"></p>
    <div></div>
    <footer><button>${t("Назад")}</button><small></small><button>${t("Далее")}</button></footer>`
  const modal=document.createElement('dialog')
  modal.className='task-editor'
  modal.setAttribute('aria-labelledby','task-editor-title')
  modal.innerHTML=`<form>
    <header><h2 id="task-editor-title">${t("Напоминание")}</h2><button type="button" aria-label="${t("Закрыть")}">✕</button></header>
    <b></b>
    <label>${t("Что сделать")}<input name="title" maxlength="250" required placeholder="${t("Например, запросить обратную связь")}"></label>
    <label>${t("Дата и время")}<input type="datetime-local" name="due" required></label>
    <label>${t("Повторять каждые N дней · 0 без повтора")}<input type="number" name="repeat" min="0" max="365" required></label>
    <p role="status"></p>
    <footer><button class="primary">${t("Сохранить напоминание")}</button></footer>
  </form>`
  document.body.append(modal)
  const [title,due,repeat]=modal.querySelectorAll('input')
  const [cancel,save]=modal.querySelectorAll('button')
  const state=root.querySelector('select')!
  const content=root.querySelector('div')!
  const message=root.querySelector('p')!
  const footer=root.querySelector('footer')!
  const [prev,next]=footer.querySelectorAll('button')
  let revision=0,offset=0
  const toast=document.createElement('button')
  toast.className='task-toast'
  toast.hidden=true
  toast.onclick=()=>{toast.hidden=true;navigate()}
  document.body.append(toast)
  {
    void listen<number>('reminders-due',({payload})=>{
      toast.textContent=`${t("Открыть напоминания ·")} `+payload
      toast.hidden=false
      if(root.isConnected)void refresh()
    }).catch(()=>{ /* The task list remains available without native events. */ })
  }

  function edit(item?:Reminder,application:number|null=null,company='',followUp=false){
    title.value=item?.title??(followUp?t("Отправить письмо после интервью"):'')
    due.value=item?.due??dateString(new Date(Date.now()+(followUp?24:1)*3600000))
    repeat.value=String(item?.repeat_days??0)
    modal.querySelector('b')!.textContent=item?.company??company
    modal.querySelector('p')!.textContent=''
    modal.showModal()
    modal.querySelector('form')!.onsubmit=async e=>{
      e.preventDefault()
      save.disabled=true
      try{
        await invoke('save_reminder',{item:{
          id:item?.id??null,application:item?.application??application,title:title.value.trim(),
          due:due.value,repeat_days:Number(repeat.value)
        }})
        modal.close()
        if(root.isConnected){state.value='active';offset=0;await refresh()}
        else document.querySelector<HTMLButtonElement>('nav [aria-pressed=true]:is(#calendar,#dashboard)')?.click()
      }catch{modal.querySelector('p')!.textContent=t("Не удалось сохранить. Проверьте название и дату.")}
      finally{save.disabled=false}
    }
  }
  cancel.onclick=()=>modal.close()
  root.querySelector('button')!.onclick=()=>edit()
  state.onchange=()=>{offset=0;void refresh()}
  prev.onclick=()=>{offset-=50;void refresh()}
  next.onclick=()=>{offset+=50;void refresh()}
  function action(label:string,run:()=>void){
    const button=document.createElement('button')
    button.textContent=label
    button.onclick=run
    return button
  }
  function row(item:Reminder){
    const line=document.createElement('div')
    const info=document.createElement('div')
    const when=document.createElement('time')
    when.textContent=new Date(item.due).toLocaleString(language,{dateStyle:'medium',timeStyle:'short'})
    if(!item.done&&item.due<=dateString(new Date()))when.className='overdue'
    const caption=document.createElement('b')
    caption.textContent=item.origin==='offer'?t('Ответить на оффер'):item.title
    info.append(when,caption)
    if(item.company&&item.application)info.append(action(item.company,()=>void open(item.application!)))
    if(item.repeat_days||item.origin){
      const note=document.createElement('small')
      note.textContent=item.origin?t("Автоматически"):`${t("Повтор ·")} `+item.repeat_days+` ${t("дн.")}`
      info.append(note)
    }
    const update=async(kind:string)=>{
      line.inert=true
      try{
        await invoke('update_reminder',{id:item.id,action:kind})
        await refresh()
      }catch{message.textContent=t("Не удалось обновить напоминание")}
      finally{line.inert=false}
    }
    line.append(info,action(item.done?t("Вернуть"):t("Готово"),()=>void update(item.done?'reopen':'complete')))
    if(!item.origin)line.append(action(t("Изменить"),()=>edit(item)),action(t("Удалить"),()=>{
      if(confirm(t("Удалить напоминание?")))void update('delete')
    }))
    return line
  }
  let previousScope=''
  async function refresh(){
    const key=scopeKey(effectiveScope('reminders'));if(key!==previousScope){previousScope=key;offset=0;content.replaceChildren()}
    const seq=++revision
    toast.hidden=true
    try{
      const entries=await invoke<Reminder[]>('reminders',{scope:effectiveScope('reminders'),done:state.value==='done',offset})
      if(seq!==revision)return
      if(!entries.length&&offset){offset-=50;void refresh();return}
      content.replaceChildren(...entries.slice(0,50).map(row))
      message.textContent=entries.length?'':t("Нет напоминаний")
      footer.hidden=!offset&&entries.length<=50
      footer.querySelector('small')!.textContent=`${t("Страница")} `+(offset/50+1)
      prev.disabled=!offset
      next.disabled=entries.length<=50
    }catch{if(seq===revision)message.textContent=t("Не удалось получить напоминания")}
  }
  async function openTask(id:number){
    const current=revision
    try{
      const item=await invoke<Reminder>('reminder',{id})
      if(current===revision&&!document.querySelector('dialog[open]'))edit(item)
    }catch{navigate()}
  }
  return {root,refresh,edit,open:openTask}
}
