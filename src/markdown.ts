import { t } from './locale'
import './notes.css'

/** Local text-only Markdown. Deliberately never create HTML, embeds, images
 * or external links from a note. The editable source is always preserved. */
function inline(source:string,parent:HTMLElement){
  let end=0
  for(const match of source.matchAll(/(\*\*([^*\n]+)\*\*|`([^`\n]+)`|\*([^*\n]+)\*)/g)){
    parent.append(source.slice(end,match.index))
    const part=document.createElement(match[2]?'strong':match[3]?'code':'em')
    part.textContent=match[2]||match[3]||match[4]
    parent.append(part)
    end=match.index+match[0].length
  }
  parent.append(source.slice(end))
}

export function renderNote(source:string){
  const root=document.createElement('div')
  root.className='note-preview'
  let list:HTMLOListElement|HTMLUListElement|null=null,code:HTMLElement|null=null
  // Bound the preview, not what is stored. Large notes stay editable in full.
  const limit=30000
  for(const line of source.slice(0,limit).split(/\r?\n/)){
    if(line.startsWith('```')){
      if(code)code=null
      else{const pre=document.createElement('pre');code=document.createElement('code');pre.append(code);root.append(pre)}
      list=null;continue
    }
    if(code){code.append(line+'\n');continue}
    if(!line.trim()){list=null;continue}
    const item=line.match(/^\s*(?:(\d+)[.)]|[-*])\s+(.+)$/)
    if(item){
      const type=item[1]?'ol':'ul'
      if(!list||list.localName!==type){list=document.createElement(type);root.append(list)}
      const li=document.createElement('li');inline(item[2],li);list.append(li);continue
    }
    list=null
    const head=line.match(/^(#{1,3})\s+(.+)$/)
    const quote=line.startsWith('> ')
    const node=document.createElement(head?(['h3','h4','h5'][head[1].length-1]):quote?'blockquote':'p')
    inline(head?head[2]:quote?line.slice(2):line,node);root.append(node)
  }
  if(source.length>limit)root.append('…')
  return root
}

export function noteEditor(input:HTMLTextAreaElement){
  const panel=document.createElement('details')
  panel.className='note-tools'
  const summary=document.createElement('summary')
  summary.textContent=t("Предпросмотр Markdown")
  const target=document.createElement('div')
  const paint=()=>{if(panel.open)target.replaceChildren(renderNote(input.value))}
  input.addEventListener('input',paint)
  panel.ontoggle=paint
  panel.append(summary,target)
  // No interactive descendant of a <label>: the control keeps its original name.
  input.closest('label')!.after(panel)
  return ()=>{panel.open=false;target.replaceChildren()}
}
