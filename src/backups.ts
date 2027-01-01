import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'

type Snapshot = {timestamp:number,bytes:number}

export function backups() {
  const root=document.createElement('div')
  root.className='backups'
  root.innerHTML=`
    <header><h2>${t("Резервные копии")}</h2><button class="primary">${t("Создать копию")}</button></header>
    <p>${t("Копия SQLite включает всю базу и содержимое всех прикреплённых PDF, независимо от фильтров. Она не зашифрована и хранится на этом компьютере в папке backups рядом с базой OfferSteps.")}</p>
    <p role="status"></p><div></div>
    <dialog aria-labelledby="restore-title"><h2 id="restore-title">${t("Восстановить данные?")}</h2><p></p>
      <footer><button>${t("Отмена")}</button><button class="primary">${t("Восстановить")}</button></footer>
    </dialog>`
  const dialog=root.querySelector('dialog')!
  const create=root.querySelector('header button') as HTMLButtonElement
  const message=root.querySelector<HTMLElement>('[role=status]')!
  const list=root.querySelector('div')!
  const [cancel,confirm]=dialog.querySelectorAll('button')
  cancel.onclick=()=>dialog.close()
  const show=(snapshot:Snapshot)=>{
    const row=document.createElement('div')
    const label=document.createElement('span')
    const date=new Date(snapshot.timestamp).toLocaleString(language)
    label.textContent=date
    const size=document.createElement('small')
    size.textContent=(snapshot.bytes/1048576).toLocaleString(language,{maximumFractionDigits:2})+` ${t("МиБ")}`
    const button=document.createElement('button')
    button.textContent=t("Восстановить…")
    button.onclick=()=>{
      dialog.querySelector('p')!.textContent=`${t("Данные будут заменены копией от")} `+date+t(". Перед заменой OfferSteps сохранит текущую базу отдельной копией.")
      confirm.onclick=()=>{
        dialog.close()
        void run('restore',snapshot.timestamp)
      }
      dialog.showModal()
      cancel.focus()
    }
    row.append(label,size,button)
    return row
  }
  async function run(action:'list'|'create'|'restore',timestamp:number|null=null){
    create.disabled=true
    list.inert=true
    message.textContent=t("Подождите…")
    const navigation=document.querySelectorAll<HTMLButtonElement>('nav button, #add')
    navigation.forEach(btn=>btn.disabled=true)
    try{
      const entries=await invoke<Snapshot[]>('backups',{action,timestamp})
      list.replaceChildren(...entries.map(show))
      if(action==='restore')window.dispatchEvent(new CustomEvent('offersteps-imported',{detail:{replaced:true}}))
      message.textContent=action==='create'?t("Копия сохранена"):action==='restore'?t("Данные восстановлены. Предыдущая база сохранена."):entries.length?'':t("Пока нет резервных копий")
    }catch{
      message.textContent=action==='restore'?t("Не удалось восстановить копию. Проверьте файл и свободное место."):t("Не удалось прочитать или сохранить копии.")
    }finally{
      navigation.forEach(btn=>btn.disabled=false)
      create.disabled=false
      list.inert=false
    }
  }
  create.onclick=()=>void run('create')
  void run('list')
  return root
}
