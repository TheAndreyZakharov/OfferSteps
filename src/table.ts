import {scopeLabel} from './resume-scope'
import { t } from './locale'
import {invoke} from '@tauri-apps/api/core'
import type {Details} from './details'
export type Summary={id:number,company:string,position:string,status:string,details:Details,total:number,passed:number,current:string|null}

const labels={
  company:t("Компания"),position:t("Должность"),status:t("Статус"),grade:t("Грейд"),source:t("Источник"),
  location:t("Место"),resume:t("Резюме"),rating:t("Оценка"),applied_on:t("Дата отклика"),recruiter:t("Рекрутер")
}
type Key=keyof typeof labels
type Column={key:Key,visible:boolean,width:number}
const keys=Object.keys(labels) as Key[]
const defaults=():Column[]=>keys.map((key,i)=>({key,visible:i<3,width:145}))
const storageKey='offersteps.columns.v1'
function preferences(){
  try{
    const data:Column[]=JSON.parse(localStorage.getItem(storageKey)??'null')
    if(Array.isArray(data)&&data.length===keys.length&&keys.every(k=>data.some(c=>c.key===k))&&
      data.every(c=>typeof c.visible==='boolean'&&Number.isInteger(c.width)&&c.width>=120&&c.width<=480)&&
      data.some(c=>c.key==='company'&&c.visible))return data
  }catch{ /* Storage can be disabled. */ }
  return defaults()
}

let columns=preferences()
function button(label:string,action:()=>void){
  const btn=document.createElement('button')
  btn.type='button'
  btn.textContent=label
  btn.onclick=action
  return btn
}

export function applicationTable(rows:Summary[],statuses:Record<string,string>,archived:boolean,sort:string,edit:(id:number)=>void,reload:()=>Promise<void>){
  const root=document.createElement('div')
  root.className='applications'
  root.innerHTML=`
    <div class="table-actions">
      <small>${t("Выберите строки для массового изменения")}</small>
      <button class="settings">${t("Столбцы")}</button>
    </div>
    <div class="bulk" hidden>
      <b></b><select aria-label="${t("Новый статус")}"><option value="">${t("Изменить статус")}</option></select>
      <button disabled>${t("Применить")}</button><button></button><button>${t("Снять выбор")}</button>
    </div>
    <div class="table-scroll"><table><thead></thead><tbody></tbody></table></div>
    <dialog class="layout" aria-labelledby="column-layout-title"><header><h2 id="column-layout-title">${t("Столбцы")}</h2><button aria-label="${t("Закрыть")}">✕</button></header>
      <div></div><footer><button>${t("По умолчанию")}</button><button class="primary">${t("Готово")}</button></footer>
    </dialog>`
  const selected=new Set<number>()
  const table=root.querySelector('table')!
  const control=root.querySelector<HTMLDialogElement>('.layout')!
  const bulk=root.querySelector<HTMLElement>('.bulk')!
  const status=bulk.querySelector('select')!
  for(const [key,value] of Object.entries(statuses))status.add(new Option(value,key))
  const [apply,archive,clear]=bulk.querySelectorAll('button')
  const master=document.createElement('input')
  master.type='checkbox'
  master.ariaLabel=t("Выбрать все строки на странице")
  function sync(){
    master.checked=selected.size===rows.length
    master.indeterminate=selected.size>0&&!master.checked
    bulk.hidden=!selected.size
    bulk.querySelector('b')!.textContent=`${t("Выбрано ·")} `+selected.size
    for(const row of table.tBodies[0].rows){
      if(!row.dataset.id)continue
      const checked=selected.has(Number(row.dataset.id))
      row.classList.toggle('selected',checked)
      row.querySelector<HTMLInputElement>('input[type=checkbox]')!.checked=checked
    }
  }
  master.onchange=()=>{
    selected.clear()
    if(master.checked)for(const item of rows)selected.add(item.id)
    sync()
  }
  clear.onclick=()=>{selected.clear();sync()}
  async function update(ids:number[],field:string,value:unknown){
    if(root.inert||!ids.length)return
    root.inert=true
    try{
      await invoke('change_applications',{ids,change:{field,value}})
      if(root.isConnected)await reload()
    }catch{
      alert(t("Не удалось сохранить изменения. Проверьте данные и повторите попытку."))
    }finally{root.inert=false}
  }
  status.onchange=()=>apply.disabled=!status.value
  apply.onclick=()=>void update([...selected],'status',status.value)
  archive.textContent=archived?t("Вернуть из архива"):t("В архив")
  archive.onclick=()=>void update([...selected],'archive',!archived)

  function draw(){
    const visible=columns.filter(c=>c.visible)
    table.style.minWidth=(visible.reduce((n,c)=>n+c.width,0)+42)+'px'
    const head=table.tHead!
    const body=table.tBodies[0]
    head.replaceChildren()
    body.replaceChildren()
    const tr=head.insertRow()
    const check=document.createElement('th')
    check.append(master)
    tr.append(check)
    for(const c of visible){
      const th=document.createElement('th')
      th.textContent=labels[c.key]
      th.style.width='calc((100% - 42px) * '+(c.width/visible.reduce((n,c)=>n+c.width,0))+')'
      tr.append(th)
    }
    let previous:string|undefined
    for(const item of rows){
      const group=sort==='group_status'?statuses[item.status]:sort==='group_company'?item.company:sort==='group_source'?String(item.details.source||t("Без источника")):undefined
      if(group!==undefined&&previous!==group){
        previous=group
        const label=body.insertRow().insertCell()
        label.colSpan=visible.length+1
        label.className='group'
        label.textContent=group
      }
      const row=body.insertRow()
      row.dataset.id=String(item.id)
      const box=document.createElement('input')
      box.type='checkbox'
      box.ariaLabel=`${t("Выбрать")} `+item.company
      box.onchange=()=>{if(box.checked)selected.add(item.id);else selected.delete(item.id);sync()}
      row.insertCell().append(box)
      for(const {key} of visible){
        const cell=row.insertCell()
        if(key==='status'){
          const badge=document.createElement('span')
          badge.textContent=statuses[item.status]
          badge.className=item.status
          const select=document.createElement('select')
          select.ariaLabel=`${t("Статус ·")} `+item.company
          for(const [id,name] of Object.entries(statuses))select.add(new Option(name,id))
          select.value=item.status
          select.onchange=()=>{const next=select.value;select.value=item.status;void update([item.id],'status',next)}
          cell.className='status-cell'
          cell.append(badge,select)
          if(item.total){
            const caption=document.createElement('small')
            caption.textContent=[item.passed+` ${t("из")} `+item.total,item.current].filter(Boolean).join(' · ')
            const bar=document.createElement('progress')
            bar.max=item.total
            bar.value=item.passed
            bar.ariaLabel=`${t("Пройдено этапов ·")} `+item.company
            cell.append(caption,bar)
          }
          continue
        }
        if(key==='resume'){
          const id=item.details.resume_version_id
          const label=typeof id==='number'?scopeLabel({kind:'version',id}):String(item.details.resume||'—')
          cell.append(button(label,()=>edit(item.id)))
          continue
        }
        const value=String(key==='company'||key==='position'?item[key]:item.details[key]??'')
        if(key==='applied_on'||key==='recruiter'){
          cell.append(button(value||'—',()=>edit(item.id)))
          continue
        }
        const start=()=>{
          const input=document.createElement('input')
          input.ariaLabel=labels[key]
          input.value=value
          if(key==='rating'){input.type='number';input.min='1';input.max='5'}
          if(key==='position'||key==='company'){input.required=true;input.pattern='.*\\S.*'}
          let finished=false
          const finish=(save:boolean)=>{
            if(finished)return
            if(save&&!input.checkValidity()){input.reportValidity();return}
            finished=true
            const next=input.value.trim()
            input.replaceWith(link)
            if(save&&next!==value)void update([item.id],key,key==='rating'?(next?Number(next):null):next)
          }
          input.onkeydown=e=>{
            if(e.isComposing)return
            if(e.key==='Escape'||e.key==='Enter'){e.preventDefault();finish(e.key==='Enter')}
          }
          input.onblur=()=>finish(input.checkValidity())
          link.replaceWith(input)
          input.select()
        }
        const link=button(value||'—',key==='company'?()=>edit(item.id):start)
        link.title=key==='company'?t("Открыть карточку"):`${t("Изменить ·")} `+labels[key]
        cell.append(link)
        if(key==='company'){
          const pen=button('✎',start)
          pen.ariaLabel=`${t("Изменить название ·")} `+item.company
          pen.className='pen'
          cell.append(pen)
        }
        if(key==='position'){
          const subtitle=document.createElement('small')
          subtitle.textContent=[!visible.some(c=>c.key==='grade')&&item.details.grade,!visible.some(c=>c.key==='location')&&item.details.location,
            !visible.some(c=>c.key==='rating')&&item.details.rating?'★ '+item.details.rating:''].filter(Boolean).join(' · ')
          if(subtitle.textContent)cell.append(subtitle)
        }
      }
    }
    sync()
  }

  function configure(){
    const panel=control.querySelector('div')!
    panel.replaceChildren()
    columns.forEach((column,index)=>{
      const line=document.createElement('label')
      const toggle=document.createElement('input')
      toggle.type='checkbox'
      toggle.checked=column.visible
      toggle.disabled=column.key==='company'
      toggle.onchange=()=>column.visible=toggle.checked
      const width=document.createElement('input')
      width.type='range'
      width.min='120'
      width.max='480'
      width.value=String(column.width)
      width.ariaLabel=`${t("Ширина ·")} `+labels[column.key]
      const size=document.createElement('output')
      size.value=width.value
      width.oninput=()=>{size.value=width.value;column.width=Number(width.value)}
      const move=(to:number)=>{
        columns.splice(index,1)
        columns.splice(to,0,column)
        configure()
      }
      const up=button('↑',()=>move(index-1))
      const down=button('↓',()=>move(index+1))
      up.disabled=!index
      down.disabled=index===columns.length-1
      up.ariaLabel=`${t("Выше ·")} `+labels[column.key]
      down.ariaLabel=`${t("Ниже ·")} `+labels[column.key]
      line.append(toggle,labels[column.key],width,size,up,down)
      panel.append(line)
    })
  }
  root.querySelector<HTMLButtonElement>('.settings')!.onclick=()=>{configure();control.showModal()}
  const [close,reset,done]=control.querySelectorAll('button')
  close.onclick=done.onclick=()=>control.close()
  reset.onclick=()=>{columns=defaults();configure()}
  control.onclose=()=>{
    try{localStorage.setItem(storageKey,JSON.stringify(columns))}catch{ /* Keep session preferences. */ }
    draw()
  }
  draw()
  return root
}
