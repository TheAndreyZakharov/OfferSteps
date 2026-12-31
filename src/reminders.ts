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
    <header><select aria-label="Состояние напоминаний">
      <option value="active">Предстоящие</option><option value="done">Завершённые</option>
    </select><button class="primary">＋ Напоминание</button></header>
    <p role="status"></p>
    <div></div>
    <footer><button>Назад</button><small></small><button>Далее</button></footer>`
  const modal=document.createElement('dialog')
  modal.className='task-editor'
  modal.innerHTML=`<form>
    <header><h2>Напоминание</h2><button type="button" aria-label="Закрыть">✕</button></header>
    <b></b>
    <label>Что сделать<input name="title" maxlength="250" required placeholder="Например, запросить обратную связь"></label>
    <label>Дата и время<input type="datetime-local" name="due" required></label>
    <label>Повторять каждые N дней · 0 без повтора<input type="number" name="repeat" min="0" max="365" required></label>
    <p role="status"></p>
    <footer><button class="primary">Сохранить напоминание</button></footer>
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
      toast.textContent='Открыть напоминания · '+payload
      toast.hidden=false
      if(root.isConnected)void refresh()
    }).catch(()=>{ /* The task list remains available without native events. */ })
  }

  function edit(item?:Reminder,application:number|null=null,company='',followUp=false){
    title.value=item?.title??(followUp?'Отправить письмо после интервью':'')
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
      }catch{modal.querySelector('p')!.textContent='Не удалось сохранить. Проверьте название и дату.'}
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
    when.textContent=new Date(item.due).toLocaleString('ru',{dateStyle:'medium',timeStyle:'short'})
    if(!item.done&&item.due<=dateString(new Date()))when.className='overdue'
    const caption=document.createElement('b')
    caption.textContent=item.title
    info.append(when,caption)
    if(item.company&&item.application)info.append(action(item.company,()=>void open(item.application!)))
    if(item.repeat_days||item.origin){
      const note=document.createElement('small')
      note.textContent=item.origin?'Автоматически':'Повтор · '+item.repeat_days+' дн.'
      info.append(note)
    }
    const update=async(kind:string)=>{
      line.inert=true
      try{
        await invoke('update_reminder',{id:item.id,action:kind})
        await refresh()
      }catch{message.textContent='Не удалось обновить напоминание'}
      finally{line.inert=false}
    }
    line.append(info,action(item.done?'Вернуть':'Готово',()=>void update(item.done?'reopen':'complete')))
    if(!item.origin)line.append(action('Изменить',()=>edit(item)),action('Удалить',()=>{
      if(confirm('Удалить напоминание?'))void update('delete')
    }))
    return line
  }
  async function refresh(){
    const seq=++revision
    toast.hidden=true
    try{
      const entries=await invoke<Reminder[]>('reminders',{done:state.value==='done',offset})
      if(seq!==revision)return
      if(!entries.length&&offset){offset-=50;void refresh();return}
      content.replaceChildren(...entries.slice(0,50).map(row))
      message.textContent=entries.length?'':'Нет напоминаний'
      footer.hidden=!offset&&entries.length<=50
      footer.querySelector('small')!.textContent='Страница '+(offset/50+1)
      prev.disabled=!offset
      next.disabled=entries.length<=50
    }catch{if(seq===revision)message.textContent='Не удалось получить напоминания'}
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
