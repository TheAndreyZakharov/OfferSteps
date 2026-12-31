import { btn, dateName, el, number, percent, statusName, tr, type Facet, type Inspect, type Report } from './insight-model'

type Entry = { label:string; value:number; facet:Facet }
const ns='http://www.w3.org/2000/svg'
function svgNode(tag:string,attrs:Record<string,string|number>={}) {
  const n=document.createElementNS(ns,tag)
  for(const [key,val] of Object.entries(attrs))n.setAttribute(key,String(val))
  return n
}
function plot(width:number,height:number,title:string){
  const svg=svgNode('svg',{viewBox:'0 0 '+width+' '+height,role:'group','aria-label':title})
  svg.classList.add('ins-plot')
  return svg
}
function clickMark(mark:SVGElement,label:string,run:()=>void){
  const title=svgNode('title'); title.textContent=label; mark.append(title)
  mark.setAttribute('role','button');mark.setAttribute('tabindex','0');mark.setAttribute('aria-label',label)
  mark.addEventListener('click',run)
  mark.addEventListener('keydown',e=>{if(e.key==='Enter'||e.key===' '){e.preventDefault();run()}})
}
function text(svg:SVGElement,x:number,y:number,value:string,anchor='start'){
  const t=svgNode('text',{x,y,'text-anchor':anchor});t.textContent=value;svg.append(t)
}
function dataRows(entries:Entry[],inspect:Inspect){
  const list=el('div');list.className='ins-data'
  for(const e of entries){
    const b=btn('',()=>inspect(e.label,e.facet))
    b.append(el('span',e.label),el('strong',number(e.value)));list.append(b)
  }
  return list
}
export function section(title:string,description:string){
  const box=el('article');box.className='ins-chart'
  box.append(el('h3',title),el('p',description))
  return box
}
function empty(){return el('p',tr('Пока нет подходящих записей.','No matching observations yet.'))}
function withTable(svg:SVGElement,entries:Entry[],inspect:Inspect){
  const box=el('div');box.append(svg)
  const details=el('details');details.append(el('summary',tr('Значения графика','Chart values')),dataRows(entries,inspect));box.append(details)
  return box
}

export function timeline(report:Report,inspect:Inspect){
  const title=tr('Динамика откликов','Submission trend')
  const box=section(title,tr('По месяцу отклика. Синий: отклики. Серый: вакансии, дошедшие до оффера.','By submission month. Blue: applications. Grey: applications that reached an offer.'))
  if(!report.trend.length){box.append(empty());return box}
  const map=new Map(report.trend.map(([m,n,o])=>[m,[n,o]]))
  const last=report.trend[report.trend.length-1][0]
  const end=new Date(last+'-01T12:00:00Z'),start=new Date(report.trend[0][0]+'-01T12:00:00Z')
  // The plotted window is bounded even if the database spans many decades.
  const floor=new Date(end);floor.setUTCMonth(floor.getUTCMonth()-23)
  if(start<floor)start.setTime(floor.getTime())
  const months:string[]=[]
  while(start<=end){months.push(start.toISOString().slice(0,7));start.setUTCMonth(start.getUTCMonth()+1)}
  const width=360,height=142,svg=plot(width,height,title),max=Math.max(1,...months.map(m=>map.get(m)?.[0]||0))
  const x=(i:number)=>months.length===1?width/2:22+(width-44)*i/(months.length-1)
  const y=(v:number)=>105-80*v/max
  for(const h of [25,65,105])svg.append(svgNode('line',{x1:22,x2:338,y1:h,y2:h,class:'ins-gridline'}))
  const entries:Entry[]=[]
  for(const k of [0,1]){
    const color=k?'var(--muted)':'var(--accent)'
    const points=months.map((m,i)=>x(i)+','+y(map.get(m)?.[k]||0)).join(' ')
    svg.append(svgNode('polyline',{points,fill:'none',stroke:color,'stroke-width':2,'stroke-linejoin':'round'}))
    months.forEach((m,i)=>{
      const val=map.get(m)?.[k]||0,mark=svgNode('circle',{cx:x(i),cy:y(val),r:4,fill:color})
      const label=dateName(m,true)+' · '+(k?tr('Офферы','Offers'):tr('Отклики','Submissions'))
      const facet={kind:k?'monthOffers':'month',key:m}
      if(val)clickMark(mark,label+' · '+val,()=>inspect(label,facet))
      svg.append(mark);if(val)entries.push({label,value:val,facet})
    })
  }
  text(svg,22,132,dateName(months[0],true))
  if(months.length>1)text(svg,338,132,dateName(last,true),'end')
  box.append(withTable(svg,entries,inspect));return box
}

export function outcomes(report:Report,inspect:Inspect){
  const title=tr('Итоги процессов','Process outcomes')
  const box=section(title,tr('Текущий исход каждой вакансии: категории не пересекаются.','One current outcome per application. Categories do not overlap.'))
  const entries=report.outcomes.map(([key,value])=>({label:statusName(key),value,facet:{kind:'outcome',key}}))
  const total=report.summary.submitted
  if(!total){box.append(empty());return box}
  const svg=plot(160,120,title);svg.classList.add('ins-donut')
  const colors=['var(--accent)','var(--ins-tone2)','var(--ins-tone3)','var(--ins-tone4)','var(--ins-tone5)','var(--ins-tone6)','var(--ins-tone7)']
  const radius=42,circ=2*Math.PI*radius;let at=0
  entries.forEach((e,i)=>{
    const length=e.value/total*circ,mark=svgNode('circle',{cx:80,cy:60,r:radius,fill:'none',stroke:colors[i%colors.length],
      'stroke-width':11,'stroke-dasharray':Math.max(.2,length-(entries.length>1?1:0))+' '+circ,'stroke-dashoffset':-at,transform:'rotate(-90 80 60)'})
    at+=length;clickMark(mark,e.label+' · '+percent(e.value,total),()=>inspect(e.label,e.facet));svg.append(mark)
  })
  text(svg,80,65,number(total),'middle')
  box.append(svg,dataRows(entries,inspect));return box
}

export function histogram(report:Report,inspect:Inspect){
  const title=tr('Распределение времени ответа','Response-time distribution')
  const box=section(title,tr('Календарные дни до первого зафиксированного ответа. Без ответа в расчёт не входит.','Calendar days until a recorded response; unresolved waits are excluded.'))
  if(!report.waits.length){box.append(empty());return box}
  const svg=plot(320,120,title),entries:Entry[]=[]
  const bins=['0','1-3','4-7','8-14','15+'],map=new Map(report.waits),max=Math.max(...map.values(),1)
  bins.forEach((b,i)=>{
    const val=map.get(b)||0,h=val/max*67,mark=svgNode('rect',{x:12+i*61,y:88-h,width:43,height:Math.max(1,h),rx:3,fill:val?'var(--accent)':'var(--line)'})
    const label=b+' '+tr('дн.','days'),facet={kind:'bucket',key:b}
    if(val){clickMark(mark,label+' · '+val,()=>inspect(label,facet)); entries.push({label,value:val,facet})}
    svg.append(mark);text(svg,33+i*61,109,b.replaceAll('-','–'),'middle');text(svg,33+i*61,80-h,String(val),'middle')
  })
  box.append(withTable(svg,entries,inspect));return box
}

export function calendar(report:Report,until:string|number|undefined,inspect:Inspect){
  const title=tr('Календарь откликов','Submission calendar')
  const box=section(title,tr('Последние 13 недель до конца периода или последнего отклика. Темнее означает больше откликов.','Last 13 weeks up to the end date or latest submission. Darker cells indicate more submissions.'))
  const endDay=typeof until==='string'?until:report.days.at(-1)?.[0]
  if(!endDay){box.append(empty());return box}
  const end=new Date(endDay+'T12:00:00Z'),start=new Date(end);start.setUTCDate(start.getUTCDate()-90)
  const map=new Map(report.days),max=Math.max(1,...map.values())
  const grid=el('div');grid.className='ins-calendar';const monday=(start.getUTCDay()+6)%7
  for(let i=0;i<91;i++){
    const d=new Date(start);d.setUTCDate(start.getUTCDate()+i)
    const key=d.toISOString().slice(0,10),n=map.get(key)||0,label=dateName(key)+' · '+n
    const cell=n?btn('',()=>inspect(label,{kind:'day',key})):el('span')
    cell.style.gridRow=String((i+monday)%7+1);cell.style.gridColumn=String(Math.floor((i+monday)/7)+1)
    cell.style.setProperty('--weight',Math.max(22,(n/max)**.55*100)+'%');cell.title=label
    if(n)cell.ariaLabel=label
    grid.append(cell)
  }
  box.append(grid,el('small',dateName(start.toISOString().slice(0,10))+' — '+dateName(endDay)))
  return box
}

export function flow(report:Report,inspect:Inspect){
  const title=tr('Переходы между статусами','Status flow')
  const box=section(title,tr('До 12 частых прямых переходов. Толщина линии показывает число разных вакансий. Архивирование не считается переходом.','Up to 12 frequent direct transitions. Ribbon width represents distinct applications. Archiving does not change the path.'))
  if(!report.flow.length){box.append(empty());return box}
  const entries=report.flow.map(([s,d,value])=>({label:statusName(s)+' → '+statusName(d),value,facet:{kind:'flow',key:s,extra:d}}))
  const sides=[new Map<string,number>(),new Map<string,number>()]
  report.flow.forEach(([s,d,n])=>{for(const [i,k] of [s,d].entries())sides[i].set(k,(sides[i].get(k)||0)+n)})
  const height=Math.max(160,Math.max(sides[0].size,sides[1].size)*34+32),svg=plot(580,height,title)
  const sum=report.flow.reduce((s,r)=>s+r[2],0),k=(height-24-Math.max(sides[0].size,sides[1].size)*17)/sum
  const cursor=[new Map<string,number>(),new Map<string,number>()]
  sides.forEach((m,i)=>{
    let y=12
    for(const [key,value] of m){const thick=value*k;cursor[i].set(key,y)
      svg.append(svgNode('rect',{x:i?385:187,y,width:5,height:thick,rx:2,fill:'var(--muted)'}))
      const raw=statusName(key);text(svg,i?399:178,y+thick/2+4,raw.length>23?raw.slice(0,22)+'…':raw,i?'start':'end');y+=thick+17}
  })
  report.flow.forEach(([s,d,n],i)=>{
    const a=cursor[0].get(s)!,b=cursor[1].get(d)!,h=n*k
    cursor[0].set(s,a+h);cursor[1].set(d,b+h)
    const path=svgNode('path',{d:'M192 '+a+' C286 '+a+' 286 '+b+' 385 '+b+' l0 '+h+' C286 '+(b+h)+' 286 '+(a+h)+' 192 '+(a+h)+' Z',
      fill:i===0?'var(--accent)':'var(--muted)',opacity:i===0?.55:.29})
    const e=entries[i];clickMark(path,e.label+' · '+n,()=>inspect(e.label,e.facet));svg.append(path)
  })
  box.append(withTable(svg,entries,inspect));return box
}

export function scatter(report:Report,inspect:Inspect){
  const title=tr('Подготовка и выступление','Preparation vs performance')
  const box=section(title,tr('Одна точка на пару оценок. Размер отражает число этапов с обеими оценками.','One point per pair of scores. Larger circles represent more stages with both ratings.'))
  if(!report.scatter.length){box.append(empty());return box}
  const svg=plot(320,160,title),entries:Entry[]=[],max=Math.max(...report.scatter.map(r=>r[2]))
  for(let i=1;i<=5;i++){
    const x=46+(i-1)*58,y=118-(i-1)*23;text(svg,x,140,String(i),'middle');text(svg,24,y+3,String(i),'middle')
    svg.append(svgNode('line',{x1:40,x2:293,y1:y,y2:y,class:'ins-gridline'}))
  }
  for(const [p,r,n] of report.scatter){
    const desc=tr('Подготовка','Preparation')+' '+p+' · '+tr('Выступление','Performance')+' '+r
    const facet={kind:'scatter',key:String(p),extra:String(r)}
    const dot=svgNode('circle',{cx:46+(p-1)*58,cy:118-(r-1)*23,r:3+Math.sqrt(n/max)*7,fill:'var(--accent)'})
    clickMark(dot,desc+' · '+n,()=>inspect(desc,facet));svg.append(dot);entries.push({label:desc,value:n,facet})
  }
  box.append(withTable(svg,entries,inspect),el('small',tr('X: подготовка · Y: выступление','X: preparation · Y: performance')));return box
}

/** Shares, not raw counts: this comparison remains useful for unequal cohorts. */
export function compareOffers(a:Report,b:Report,inspect:(side:'A'|'B')=>void){
  const box=el('div');box.className='ins-compare'
  for(const [side,r] of [['A',a],['B',b]] as const){
    const {offers,submitted}=r.summary,p=percent(offers,submitted)
    const row=btn('',()=>inspect(side));row.disabled=!submitted
    row.ariaLabel=side+' · '+tr('Конверсия в оффер','Offer conversion')+' · '+p
    const rail=el('span'),fill=el('i');fill.style.width=(submitted?offers/submitted*100:0)+'%';rail.append(fill)
    row.append(el('b',side),rail,el('strong',p));box.append(row)
  }
  return box
}
