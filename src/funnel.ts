import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'

type Group = { name:string, count:number, offers:number, invited:number }
type Report = {
  counts:number[], overlap:number[], sources:Group[], resumes:Group[], source_total:number, resume_total:number,
  open:number, rejected:number, withdrawn:number, silent:number
}
type Member = { id:number, company:string, position:string, applied:string }
const milestones=[t("Отклики"),t("Приглашения"),t("Интервью пройдены"),t("Офферы"),t("Офферы приняты")]
const percent=(n:number,d:number)=>d?(n/d).toLocaleString(language,{style:'percent',maximumFractionDigits:1}):'—'

function element<K extends keyof HTMLElementTagNameMap>(tag:K,text=''){
  const node=document.createElement(tag)
  node.textContent=text
  return node
}

export function funnel(open:(id:number)=>Promise<void>){
  const root=element('div')
  root.className='funnel'
  root.innerHTML=`
    <header><h2>${t("Воронка откликов")}</h2><button>${t("Сбросить")}</button></header>
    <div class="period"><label>${t("Дата отклика с")}<input type="date"></label><label>${t("по")}<input type="date"></label></div>
    <div class="chips"></div><div class="report" aria-live="polite"></div>`
  const [from,until]=root.querySelectorAll('input')
  const panel=root.querySelector<HTMLElement>('.report')!
  const chips=root.querySelector<HTMLElement>('.chips')!
  let source:string|null=null,resume:string|null=null,revision=0,queuedStep:number|null=null
  const filter=()=>({from:from.value,until:until.value,source,resume})
  const choose=(key:'source'|'resume',name:string|null)=>{
    queuedStep=null
    if(key==='source')source=name
    else resume=name
    void refresh()
  }
  from.onchange=until.onchange=()=>{queuedStep=null;void refresh()}
  root.querySelector('button')!.onclick=()=>{
    queuedStep=null
    from.value=until.value=''
    source=resume=null
    void refresh()
  }
  function comparison(title:string,groups:Group[],key:'source'|'resume',total:number,seq:number){
    const cohort=filter()
    const block=element('details')
    block.open=true
    block.append(element('summary',title))
    const table=element('table')
    const head=table.createTHead().insertRow()
    for(const label of [t("Группа"),t("Отклики"),t("Приглашения"),t("Офферы"),t("В оффер")])head.append(element('th',label))
    const body=table.createTBody()
    let cursor=0
    const more=element('button',t("Показать ещё"))
    const append=(page:Group[])=>{
      for(const group of page){
        const row=body.insertRow()
        const btn=element('button',group.name||t("Не указано"))
        btn.onclick=()=>choose(key,group.name)
        row.insertCell().append(btn)
        for(const value of [group.count,group.invited,group.offers,percent(group.offers,group.count)])row.insertCell().textContent=String(value)
      }
      cursor+=page.length
      more.hidden=!page.length||cursor>=total
    }
    more.onclick=async()=>{
      more.disabled=true
      more.textContent=t("Загрузка…")
      try{
        const page=await invoke<Group[]>('funnel_groups',{filter:cohort,dimension:key,offset:cursor})
        if(seq!==revision)return
        append(page)
        more.textContent=t("Показать ещё")
      }catch{if(seq===revision)more.textContent=t("Повторить загрузку")}
      finally{more.disabled=false}
    }
    append(groups)
    block.append(table,more)
    return block
  }

  async function refresh(){
    const seq=++revision
    chips.replaceChildren()
    for(const key of ['source','resume'] as const){
      const name=filter()[key]
      if(name===null)continue
      const chip=element('button',(key==='source'?`${t("Источник ·")} `:`${t("Резюме ·")} `)+(name||t("Не указано"))+' ×')
      chip.onclick=()=>choose(key,null)
      chips.append(chip)
    }
    if(from.value&&until.value&&from.value>until.value){
      panel.textContent=t("Начало периода должно быть не позже его окончания.")
      return
    }
    panel.textContent=t("Расчёт…")
    let data:Report
    try{data=await invoke<Report>('funnel',{filter:filter()})}
    catch{if(seq===revision)panel.textContent=t("Не удалось рассчитать воронку");return}
    if(seq!==revision)return
    const {counts,overlap}=data
    if(!counts[0]){
      queuedStep=null
      panel.textContent=t("Откликов за этот период нет. Укажите дату отклика или выберите статус «Отклик отправлен» в карточке.")
      return
    }
    panel.replaceChildren()
    const head=element('div')
    head.className='step'
    for(const label of [t("Этап"),t("Всего"),t("От откликов"),t("От пред.")])head.append(element('span',label))
    panel.append(head)
    const members=element('div')
    members.className='members'
    let selection=0
    const buttons:HTMLButtonElement[]=[]
    milestones.forEach((label,step)=>{
      const row=element('button')
      buttons.push(row)
      row.className='step'
      const bar=element('span',label)
      bar.style.setProperty('--share',100*counts[step]/counts[0]+'%')
      row.append(bar,element('b',String(counts[step])),element('span',percent(counts[step],counts[0])),
        element('span',step?percent(overlap[step-1],counts[step-1]):'—'))
      row.disabled=!counts[step]
      row.onclick=()=>{
        const active=row.ariaPressed!=='true'
        buttons.forEach(btn=>btn.ariaPressed=String(active&&row===btn))
        members.replaceChildren()
        const token=++selection
        if(!active)return
        const more=element('button',t("Показать ещё"))
        let offset=0
        const fetch=async()=>{
          more.disabled=true
          more.textContent=t("Загрузка…")
          try{
            const entries=await invoke<Member[]>('funnel_members',{filter:filter(),step,offset})
            if(seq!==revision||token!==selection)return
            for(const item of entries){
              const link=element('button',item.company+' · '+item.position+' · '+item.applied)
              link.onclick=()=>void open(item.id)
              members.insertBefore(link,more)
            }
            offset+=entries.length
            more.hidden=offset>=counts[step]||!entries.length
            more.textContent=t("Показать ещё")
          }catch{more.textContent=t("Повторить загрузку")}
          finally{more.disabled=false}
        }
        more.onclick=()=>void fetch()
        members.append(more)
        void fetch()
      }
      panel.append(row)
    })
    panel.append(members)
    panel.append(element('p',t("Включены архивные вакансии с датой отклика или статусом отправки в истории. Последний столбец показывает долю вакансий с предыдущего этапа, дошедших до этого. Пропущенные этапы не засчитываются.")))
    const outcomes=element('div')
    outcomes.className='outcomes'
    for(const [label,count] of Object.entries({[t("В работе")]:data.open,[t("Отказы работодателя")]:data.rejected,[t("Мои отказы")]:data.withdrawn,[t("Без ответа")]:data.silent})){
      const tile=element('span',label)
      tile.prepend(element('b',String(count)))
      outcomes.append(tile)
    }
    panel.append(outcomes,element('p',t("Незавершённые процессы входят в число откликов. При малой выборке сравнивайте абсолютные значения. Нажмите на группу, чтобы отфильтровать воронку.")),
      comparison(t("Источники вакансий"),data.sources,'source',data.source_total??data.sources.length,seq),comparison(t("Версии резюме"),data.resumes,'resume',data.resume_total??data.resumes.length,seq))
    if(queuedStep!==null){const step=queuedStep;queuedStep=null;buttons[step]?.click()}
  }
  function selectDay(date:string,step?:number){
    queuedStep=typeof step==='number'&&Number.isInteger(step)&&step>=0&&step<milestones.length?step:null
    from.value=until.value=date
    source=resume=null
  }
  return {root,refresh,selectDay}
}
