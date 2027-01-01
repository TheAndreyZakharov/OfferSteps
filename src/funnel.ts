import { effectiveScope, type ResumeScope } from './resume-scope'
import { resumeComparison } from './resume-comparison'
import { t, language } from './locale'
import { invoke } from '@tauri-apps/api/core'
import { tr, number } from './insight-model'
import { milestoneVisual, pipeline, memberSubtitle, type Progress, type Bucket } from './funnel-visual'
import { chartTooltip } from './chart-tooltip'

type Group = { name:string, count:number, offers:number, invited:number }
type Report = {
  counts:number[], overlap:number[], sources:Group[], resumes:Group[], source_total:number, resume_total:number,
  open:number, rejected:number, withdrawn:number, silent:number, progress?:Progress, trend?:[string,number,number][]
}
type Member = { id:number, company:string, position:string, applied:string, status?:string,last_activity?:string|null,planned_day?:string|null }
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
  const attentionLabel=element('label',tr('Сигнал без обновлений','Flag no updates after'))
  const attention=element('select')
  for(const days of [7,14,30,60])attention.add(new Option(days+' '+tr('дн.','days'),String(days)))
  attention.value='14';attentionLabel.append(attention)
  root.querySelector('.period')!.append(attentionLabel)
  const panel=root.querySelector<HTMLElement>('.report')!
  const chips=root.querySelector<HTMLElement>('.chips')!
  const profiles=resumeComparison(milestones,open);panel.before(profiles.root)
  let source:string|null=null,resume:string|null=null,revision=0,queuedStep:number|null=null
  const filter=()=>({from:from.value,until:until.value,source,resume,attentionDays:Number(attention.value)})
  const choose=(key:'source'|'resume',name:string|null)=>{
    queuedStep=null
    if(key==='source')source=name
    else resume=name
    void refresh()
  }
  from.onchange=until.onchange=attention.onchange=()=>{queuedStep=null;void refresh()}
  root.querySelector('button')!.onclick=()=>{
    queuedStep=null
    from.value=until.value=''
    attention.value='14'
    profiles.reset()
    source=resume=null
    void refresh()
  }
  function comparison(title:string,groups:Group[],key:'source'|'resume',total:number,seq:number,scope:ResumeScope){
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
        const page=await invoke<Group[]>('funnel_groups',{scope,filter:cohort,dimension:key,offset:cursor})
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
    const seq=++revision,scope=effectiveScope('analytics'),requestFilter=filter()
    profiles.pause()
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
    try{data=await invoke<Report>('funnel',{scope,filter:requestFilter})}
    catch{if(seq===revision)panel.textContent=t("Не удалось рассчитать воронку");return}
    if(seq!==revision)return
    profiles.update(requestFilter,scope,data)
    const {counts,overlap}=data
    if(!counts[0]){
      queuedStep=null
      panel.textContent=t("Откликов за этот период нет. Укажите дату отклика или выберите статус «Отклик отправлен» в карточке.")
      return
    }
    panel.replaceChildren()
    const buttons:HTMLButtonElement[]=[]
    const chart=milestoneVisual(milestones,counts,overlap,i=>buttons[i]?.click())
    panel.append(chart.root)
    const head=element('div')
    head.className='step'
    for(const label of [t("Этап"),t("Всего"),t("От откликов"),t("От пред.")])head.append(element('span',label))
    panel.append(head)
    const members=element('div')
    members.className='members'
    members.id='funnel-historical-members'
    members.setAttribute('role','region')
    members.ariaLabel=tr('Вакансии выбранного этапа','Applications for selected milestone')
    let selection=0
    milestones.forEach((label,step)=>{
      const row=element('button')
      buttons.push(row)
      row.className='step'
      const bar=element('span',label)
      bar.style.setProperty('--share',100*counts[step]/counts[0]+'%')
      row.append(bar,element('b',String(counts[step])),element('span',percent(counts[step],counts[0])),
        element('span',step?percent(overlap[step-1],counts[step-1]):'—'))
      row.ariaPressed='false'
      row.setAttribute('aria-controls',members.id)
      row.disabled=!counts[step]
      chartTooltip(row,label+' · '+number(counts[step])+' / '+number(counts[0])+' ('+percent(counts[step],counts[0])+')')
      row.onclick=()=>{
        const active=row.ariaPressed!=='true'
        buttons.forEach(btn=>btn.ariaPressed=String(active&&row===btn))
        chart.select(active?step:null)
        members.replaceChildren()
        const token=++selection
        if(!active)return
        const selectedTitle=element('h4',label+' · '+number(counts[step]))
        selectedTitle.tabIndex=-1
        const more=element('button',t("Показать ещё"))
        let offset=0
        const fetch=async()=>{
          more.disabled=true
          more.textContent=t("Загрузка…")
          try{
            const entries=await invoke<Member[]>('funnel_members',{scope,filter:requestFilter,step,offset})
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
        members.append(selectedTitle,more)
        selectedTitle.focus()
        void fetch()
      }
      panel.append(row)
    })
    panel.append(members)
    panel.append(element('p',t("Включены архивные вакансии с датой отклика или статусом отправки в истории. Последний столбец показывает долю вакансий с предыдущего этапа, дошедших до этого. Пропущенные этапы не засчитываются.")))
    if(data.progress){
      const snapshot=data.progress,cohort=requestFilter,detail=element('div')
      detail.className='pipeline-members';detail.hidden=true;detail.id='funnel-progress-members'
      let currentButton:HTMLButtonElement|null=null,token=0
      const map=pipeline(snapshot,counts[0],(phase,bucket:Bucket,count,title,button)=>{
        const active=button!==currentButton
        currentButton?.setAttribute('aria-pressed','false')
        currentButton=active?button:null
        detail.replaceChildren()
        const request=++token
        detail.hidden=!active
        if(!active)return
        button.ariaPressed='true'
        const header=element('h4',title+' · '+number(count)),list=element('div'),notice=element('p')
        header.tabIndex=-1
        const close=element('button',tr('Закрыть список','Close list'))
        close.onclick=()=>{token++;button.ariaPressed='false';currentButton=null;detail.hidden=true;detail.replaceChildren();button.focus()}
        detail.onkeydown=e=>{if(e.key==='Escape'){e.preventDefault();close.click()}}
        list.className='members';notice.setAttribute('role','status')
        const more=element('button',t("Показать ещё"))
        let offset=0
        const fetch=async()=>{
          more.disabled=true;notice.textContent=t("Загрузка…")
          try{
            const entries=await invoke<Member[]>('funnel_members',{scope,filter:cohort,step:phase,bucket,asOf:snapshot.as_of,offset})
            if(seq!==revision||request!==token)return
            for(const item of entries){
              const record=element('button',item.company+' · '+item.position)
              record.append(element('small',memberSubtitle({...item,last_activity:item.last_activity??undefined,planned_day:item.planned_day??undefined})))
              record.onclick=()=>void open(item.id)
              list.append(record)
            }
            offset+=entries.length
            more.hidden=offset>=count||!entries.length
            notice.textContent=tr('Показано: ','Shown: ')+number(offset)+' / '+number(count)
            more.textContent=t("Показать ещё")
          }catch{if(seq===revision&&request===token){notice.textContent=tr('Не удалось загрузить вакансии.','Applications could not be loaded.');more.textContent=t("Повторить загрузку")}}
          finally{more.disabled=false}
        }
        more.onclick=()=>void fetch()
        detail.append(header,close,list,notice,more)
        detail.scrollIntoView({block:'nearest'});header.focus({preventScroll:true})
        void fetch()
      })
      map.append(detail)
      panel.append(map)
    }
    const outcomes=element('div')
    outcomes.className='outcomes'
    for(const [label,count] of Object.entries({[t("В работе")]:data.open,[t("Отказы работодателя")]:data.rejected,[t("Мои отказы")]:data.withdrawn,[t("Без ответа")]:data.silent})){
      const tile=element('span',label)
      tile.prepend(element('b',String(count)))
      outcomes.append(tile)
    }
    panel.append(outcomes,element('p',t("Незавершённые процессы входят в число откликов. При малой выборке сравнивайте абсолютные значения. Нажмите на группу, чтобы отфильтровать воронку.")),
      comparison(t("Источники вакансий"),data.sources,'source',data.source_total??data.sources.length,seq,scope),comparison(tr("Текстовые метки резюме","Résumé text labels"),data.resumes,'resume',data.resume_total??data.resumes.length,seq,scope))
    if(queuedStep!==null){const step=queuedStep;queuedStep=null;buttons[step]?.click()}
  }
  function selectDay(date:string,step?:number){
    queuedStep=typeof step==='number'&&Number.isInteger(step)&&step>=0&&step<milestones.length?step:null
    from.value=until.value=date
    source=resume=null
  }
  return {root,refresh,selectDay}
}
