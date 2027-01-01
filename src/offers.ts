import {effectiveScope,scopeKey} from './resume-scope'
import { t, language } from './locale'
import {invoke} from '@tauri-apps/api/core'

type Terms={
  salary:number|null,currency:string,basis:string,deadline:string,conditions:string,
  responsibilities:string,prospects:string,rating:number|null
}
type Offer={id:number,company:string,position:string,status:string,archived:boolean,location:string,work_mode:string,terms:Terms}

const basis:Record<string,string>={net:t("На руки"),gross:t("До налогов")}
function create<K extends keyof HTMLElementTagNameMap>(tag:K,text=''){
  const node=document.createElement(tag)
  node.textContent=text
  return node
}
function display(item:Offer){
  const t=item.terms
  const salary=t.salary===null?'':t.salary.toLocaleString(language)+' '+t.currency
  return [
    salary,basis[t.basis],t.deadline?new Date(t.deadline+'T12:00').toLocaleDateString(language):'',
    [item.work_mode,item.location].filter(Boolean).join(' · '),
    t.conditions,t.responsibilities,t.prospects,t.rating?'★ '+t.rating+' / 5':''
  ]
}

export function offers(statuses:Record<string,string>,open:(id:number)=>Promise<void>){
  const root=create('div')
  root.className='offers'
  root.innerHTML=`
    <header><label class="archive-option"><input type="checkbox"> ${t("Включить архив")}</label>
      <button>${t("Сравнить выбранные")}</button></header>
    <div class="choices"></div><div class="comparison"></div>
    <footer><button>${t("Назад")}</button><small></small><button>${t("Далее")}</button></footer>
    <dialog aria-labelledby="terms-editor-title"><form>
      <header><h2 id="terms-editor-title">${t("Условия оффера")}</h2><button type="button" aria-label="${t("Закрыть")}">✕</button></header>
      <b></b>
      <div class="stage-grid">
        <label>${t("Зарплата в месяц")}<input name="salary" type="number" min="0" max="999999999999"></label>
        <label>${t("Валюта")}<input name="currency" maxlength="12" placeholder="RUB"></label>
        <label>${t("Налоги")}<select name="basis"><option value="">${t("Не указано")}</option><option value="gross">${t("До налогов")}</option><option value="net">${t("На руки")}</option></select></label>
        <label>${t("Ответить до")}<input name="deadline" type="date"></label>
      </div>
      <label>${t("Условия и бонусы")}<textarea name="conditions"></textarea></label>
      <label>${t("Обязанности")}<textarea name="responsibilities"></textarea></label>
      <label>${t("Перспективы")}<textarea name="prospects"></textarea></label>
      <label>${t("Оценка оффера · 1–5")}<input name="rating" type="number" min="1" max="5"></label>
      <p role="status"></p>
      <footer><button class="primary">${t("Сохранить")}</button></footer>
    </form></dialog>`
  const archived=root.querySelector('input')!
  const choices=root.querySelector<HTMLElement>('.choices')!
  const panel=root.querySelector<HTMLElement>('.comparison')!
  const dialog=root.querySelector('dialog')!
  const form=dialog.querySelector('form')!
  const compare=root.querySelector<HTMLButtonElement>('header button')!
  const footer=root.querySelector('footer')!
  const [prev,next]=footer.querySelectorAll('button')
  const selected=new Map<number,Offer>()
  let offset=0,revision=0,comparing=false
  let page:Offer[]=[]
  function edit(item:Offer){
    form.querySelector('b')!.textContent=item.company+' · '+item.position
    form.querySelector('p')!.textContent=''
    for(const [key,value] of Object.entries(item.terms)){
      const input=form.elements.namedItem(key) as HTMLInputElement
      input.value=String(value??'')
    }
    dialog.showModal()
    form.onsubmit=async e=>{
      e.preventDefault()
      const save=form.querySelector<HTMLButtonElement>('.primary')!
      const data=Object.fromEntries(new FormData(form))
      const terms={...data,rating:data.rating?Number(data.rating):null,salary:data.salary?Number(data.salary):null}
      save.disabled=true
      try{
        await invoke('save_offer',{id:item.id,terms})
        dialog.close()
        if(selected.has(item.id))selected.set(item.id,{...item,terms:terms as Terms})
        await refresh()
      }catch{form.querySelector('p')!.textContent=t("Не удалось сохранить условия")}
      finally{save.disabled=false}
    }
  }
  dialog.querySelector('button')!.onclick=()=>dialog.close()
  function draw(){
    compare.disabled=!comparing&&selected.size<2
    compare.textContent=comparing?t("Все предложения"):`${t("Сравнить ·")} `+selected.size
    choices.hidden=comparing
    footer.hidden=comparing||(!offset&&page.length<=30)
    prev.disabled=!offset
    next.disabled=page.length<=30
    footer.querySelector('small')!.textContent=`${t("Страница")} `+(offset/30+1)
    choices.replaceChildren()
    panel.replaceChildren()
    const items=comparing?[...selected.values()]:page.slice(0,30)
    if(!items.length){
      panel.append(create('p',t("Здесь появятся вакансии, для которых отмечено получение, принятие или отклонение оффера.")))
      return
    }
    const table=create('table')
    table.style.width=(160+items.length*225)+'px'
    const head=table.createTHead().insertRow()
    head.append(create('th',t("Предложение")))
    const body=table.createTBody()
    const rows=[t("В месяц"),t("Налоги"),t("Ответить до"),t("Формат и место"),t("Условия"),t("Обязанности"),t("Перспективы"),t("Оценка")].map(title=>{
      const row=body.insertRow()
      const label=create('th',title)
      label.scope='row'
      row.append(label)
      return row
    })
    for(const item of items){
      const cell=create('th')
      const link=create('button',item.company)
      link.onclick=()=>void open(item.id)
      const terms=create('button',t("Условия"))
      terms.onclick=()=>edit(item)
      const check=create('input')
      check.type='checkbox'
      check.ariaLabel=`${t("Сравнить ·")} `+item.company+' · '+item.position
      check.checked=selected.has(item.id)
      check.hidden=comparing
      check.onchange=()=>{
        if(check.checked)selected.set(item.id,item)
        else selected.delete(item.id)
        compare.disabled=selected.size<2
        compare.textContent=`${t("Сравнить ·")} `+selected.size
      }
      cell.append(check,link,create('small',item.position),create('small',statuses[item.status]+(item.archived?` ${t("· Архив")}`:'')),terms)
      head.append(cell)
      display(item).forEach((value,i)=>rows[i].insertCell().textContent=value||'—')
    }
    panel.append(table)
  }
  let previousScope=''
  async function refresh(resetSelection=false){
    const key=scopeKey(effectiveScope('offers'));if(key!==previousScope){previousScope=key;offset=0;resetSelection=true}
    if(resetSelection){selected.clear();comparing=false}
    const seq=++revision
    try{
      const records=await invoke<Offer[]>('offers',{scope:effectiveScope('offers'),offset,includeArchive:archived.checked})
      if(seq!==revision)return
      if(!records.length&&offset){offset-=30;void refresh();return}
      page=records
      for(const item of page)if(selected.has(item.id))selected.set(item.id,item)
      draw()
    }catch{if(seq===revision)panel.textContent=t("Не удалось загрузить предложения")}
  }
  archived.onchange=()=>{offset=0;void refresh(true)}
  compare.onclick=()=>{comparing=!comparing;draw()}
  next.onclick=()=>{offset+=30;void refresh()}
  prev.onclick=()=>{offset-=30;void refresh()}
  return {root,refresh}
}
