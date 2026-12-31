import { invoke } from '@tauri-apps/api/core'

type Snapshot = {timestamp:number,bytes:number}

export function backups() {
  const root=document.createElement('div')
  root.className='backups'
  root.innerHTML=`
    <header><h2>Резервные копии</h2><button class="primary">Создать копию</button></header>
    <p>Копии хранятся на этом компьютере в папке backups рядом с базой OfferSteps. Они содержат все вакансии, заметки и историю собеседований.</p>
    <p role="status"></p><div></div>
    <dialog><h2>Восстановить данные?</h2><p></p>
      <footer><button>Отмена</button><button class="primary">Восстановить</button></footer>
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
    const date=new Date(snapshot.timestamp).toLocaleString('ru')
    label.textContent=date
    const size=document.createElement('small')
    size.textContent=(snapshot.bytes/1048576).toLocaleString('ru',{maximumFractionDigits:2})+' МиБ'
    const button=document.createElement('button')
    button.textContent='Восстановить…'
    button.onclick=()=>{
      dialog.querySelector('p')!.textContent='Данные будут заменены копией от '+date+'. Перед заменой OfferSteps сохранит текущую базу отдельной копией.'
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
    message.textContent='Подождите…'
    const navigation=document.querySelectorAll<HTMLButtonElement>('nav button, #add')
    navigation.forEach(btn=>btn.disabled=true)
    try{
      const entries=await invoke<Snapshot[]>('backups',{action,timestamp})
      list.replaceChildren(...entries.map(show))
      message.textContent=action==='create'?'Копия сохранена':action==='restore'?'Данные восстановлены. Предыдущая база сохранена.':entries.length?'':'Пока нет резервных копий'
    }catch{
      message.textContent=action==='restore'?'Не удалось восстановить копию. Проверьте файл и свободное место.':'Не удалось прочитать или сохранить копии.'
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
