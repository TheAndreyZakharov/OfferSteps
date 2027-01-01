import {invoke} from '@tauri-apps/api/core'
import {catalog,catalogAvailable,refreshCatalog,globalScope,setGlobal,scopeKey,scopeLabel,tr,type ResumeProfile,type ResumeVersion,type ResumeScope} from './resume-scope'
import {icon} from './workspace'

const c={
  title:tr('Роли и версии','Roles & versions'),intro:tr('Храните каждую отправленную версию отдельно. Новый PDF — новая версия; старые отклики останутся связаны со своим резюме.','Keep each résumé you send as its own version. A new PDF gets a new version, so past applications stay linked to the original.'),
  newRole:tr('Добавить роль','Add role'),newVersion:tr('Добавить версию','Add version'),noRoles:tr('С какого направления начнём?','Which role are you applying for?'),
  empty:tr('Создайте роль, например «Дизайнер», затем добавьте v1 и выберите её PDF.','Create a role, such as Designer, then add v1 and choose its PDF.'),
  rename:tr('Переименовать','Rename'),archive:tr('В архив','Archive'),restore:tr('Вернуть из архива','Unarchive'),archived:tr('В архиве','Archived'),
  noVersions:tr('Версий пока нет.','No versions yet.'),noFile:tr('PDF не прикреплён','No PDF attached'),
  attach:tr('Выбрать PDF…','Choose PDF…'),download:tr('Сохранить PDF как…','Save PDF as…'),
  use:tr('Выбрать глобально','Use globally'),using:tr('Глобальный выбор','Global selection'),
  role:tr('Название роли','Role name'),version:tr('Метка версии','Version label'),save:tr('Сохранить','Save'),cancel:tr('Отмена','Cancel'),
  retry:tr('Повторить','Retry'),loadFail:tr('Не удалось загрузить резюме.','Could not load your résumé library.'),
  local:tr('PDF хранится на устройстве. Чтобы открыть копию в системном просмотрщике, сначала сохраните её в выбранную папку.','PDFs stay on this device. To view a copy in your PDF reader, save it to a folder of your choice.'),
  cancelFile:tr('Выбор отменён. Ничего не изменилось.','Cancelled. Nothing changed.'),
  saved:tr('Сохранено.','Saved.'),failed:tr('Не удалось сохранить. Проверьте, что название не повторяется, и попробуйте ещё раз.','Could not save. Check that the name is unique and try again.'),
  failedFile:tr('Не удалось прочитать или записать PDF. Проверьте доступ к файлу.','Could not read or save the PDF. Check file permissions.'),
  chooseNew:tr('Эта версия уже содержит PDF. Создайте новую версию для другого файла.','This version already has a PDF. Add a version for another file.'),
  invalid:tr('Выберите корректный PDF-файл.','Choose a valid PDF file.'),limit:tr('Размер PDF не должен превышать 16 МиБ.','Choose a PDF no larger than 16 MiB.'),
  archiveHint:tr('Архивные версии остаются в статистике, но недоступны для новых откликов.','Archived versions remain in reports, but cannot be assigned to new applications.')
}
function node<K extends keyof HTMLElementTagNameMap>(tag:K,text=''){
  const el=document.createElement(tag);el.textContent=text;return el
}
function action(name:string,callback:()=>void,key?:string){
  const btn=node('button',name);btn.type='button';btn.onclick=callback
  if(key)btn.dataset.resumeAction=key
  return btn
}
/** Renderer receives metadata only. The native picker and export dialog own file IO. */
export function resumeLibrary(changed:()=>void){
  const root=node('div');root.className='resume-library'
  const head=node('header'),titles=node('div')
  titles.append(node('h2',c.title),node('p',c.intro))
  const add=action(c.newRole,()=>editProfile(),'add-role');add.className='primary'
  head.append(titles,add)
  const status=node('p');status.setAttribute('role','status');status.setAttribute('aria-live','polite')
  const list=node('div'),foot=node('p',c.local+' '+c.archiveHint);foot.className='resume-foot'
  const dialog=node('dialog');dialog.setAttribute('aria-labelledby','resume-dialog-title')
  const form=node('form'),heading=node('h2');heading.id='resume-dialog-title'
  const label=node('label'),desc=node('p'),input=node('input')
  input.required=true;input.maxLength=128;input.pattern='.*\\S.*';input.autocomplete='off'
  const formMsg=node('p');formMsg.setAttribute('role','status')
  const cancel=action(c.cancel,()=>{if(!busy)dialog.close()})
  const save=node('button',c.save);save.className='primary';save.type='submit'
  const buttons=node('footer');buttons.append(cancel,save);form.append(heading,label,input,desc,formMsg,buttons);input.id='resume-name';label.htmlFor=input.id
  dialog.append(form);root.append(head,status,list,foot,dialog)
  let busy=false,commit:((name:string)=>Promise<number>)|null=null
  let focusKey=''
  dialog.oncancel=e=>{if(busy)e.preventDefault()}
  function lock(value:boolean){busy=value;list.inert=value;add.disabled=value;input.disabled=save.disabled=cancel.disabled=value;root.setAttribute('aria-busy',String(value))}
  function edit(title:string,caption:string,initial:string,hint:string,cb:(name:string)=>Promise<number>,key:string){
    if(busy)return
    commit=cb;focusKey=key;heading.textContent=title;label.textContent=caption;desc.textContent=hint;formMsg.textContent='';input.value=initial
    dialog.showModal();input.focus();input.select()
  }
  const saveRole=(p:ResumeProfile,name:string,archived:boolean)=>invoke<number>('save_resume_profile',{id:p.id,name,archived})
  const saveVersion=(v:ResumeVersion,label:string,archived:boolean)=>invoke<number>('save_resume_version',{id:v.id,profileId:v.profile_id,label,archived})
  function editProfile(p?:ResumeProfile){
    edit(p?c.rename+' · '+p.name:c.newRole,c.role,p?.name??'',tr('Например: аналитик данных','For example: Data Analyst'),
      name=>p?saveRole(p,name,p.archived):invoke('save_resume_profile',{name,archived:false}),p?'profile-'+p.id:'new-profile')
  }
  function editVersion(p:ResumeProfile,v?:ResumeVersion){
    const labels=new Set(catalog().versions.filter(v=>v.profile_id===p.id).map(v=>v.label));let n=1;while(labels.has('v'+n))n++
    edit(v?c.rename+' · '+p.name:c.newVersion+' · '+p.name,c.version,v?.label??'v'+n,tr('Например: v1 или v2. PDF можно добавить после сохранения.','For example: v1 or v2. You can attach a PDF after saving.'),
      label=>v?saveVersion(v,label,v.archived):invoke('save_resume_version',{profileId:p.id,label,archived:false}),v?'version-'+v.id:'new-version')
  }
  async function refresh(){await refreshCatalog();changed();if(root.isConnected)draw()}
  function focus(key:string){root.querySelector<HTMLButtonElement>('[data-resume-action="'+key+'"]')?.focus({preventScroll:true})}
  form.onsubmit=async e=>{
    e.preventDefault();if(busy||!commit||!input.value.trim())return
    const value=input.value.trim();lock(true)
    try{
      const id=await commit(value);dialog.close();await refresh()
      status.textContent=catalogAvailable()?c.saved:c.loadFail
      lock(false);focus(focusKey==='new-profile'?'add-version-'+id:focusKey==='new-version'?'attach-'+id:focusKey)
    }catch{formMsg.textContent=c.failed}finally{lock(false)}
  }
  async function mutate(op:()=>Promise<unknown>,key:string){
    if(busy)return
    lock(true)
    try{await op();await refresh();status.textContent=catalogAvailable()?c.saved:c.loadFail}
    catch{status.textContent=c.failed}finally{lock(false);focus(key)}
  }
  async function file(v:ResumeVersion,attach:boolean){
    if(busy)return
    lock(true);status.textContent=''
    try{
      const ok=await invoke<boolean>(attach?'import_resume_pdf':'export_resume_pdf',{id:v.id})
      if(ok&&attach)await refresh()
      status.textContent=ok?c.saved:c.cancelFile
    }catch(e){status.textContent=({invalid_pdf:c.invalid,pdf_limit:c.limit,pdf_locked:c.chooseNew,pdf_unavailable:c.noFile} as Record<string,string>)[String(e)]??c.failedFile}
    finally{lock(false);focus((catalog().versions.find(row=>row.id===v.id)?.has_pdf?'download-':'attach-')+v.id)}
  }
  function choose(s:ResumeScope){
    const selected=scopeKey(s)===scopeKey(globalScope())
    const b=action(selected?c.using:c.use,()=>{setGlobal(s);changed();draw();focus('use-'+scopeKey(s))},'use-'+scopeKey(s))
    b.className='resume-use';b.ariaPressed=String(selected);b.ariaLabel=(selected?c.using:c.use)+' · '+scopeLabel(s)
    return b
  }
  function draw(){
    list.replaceChildren();add.disabled=!catalogAvailable()
    if(!catalogAvailable()){
      list.append(node('p',c.loadFail),action(c.retry,()=>void refresh()));return
    }
    if(!catalog().profiles.length){
      const empty=node('div');empty.className='resume-empty';empty.append(node('h3',c.noRoles),node('p',c.empty));list.append(empty);return
    }
    for(const p of catalog().profiles){
      const block=node('div');block.className='resume-role'
      const header=node('div');header.className='resume-role-head'
      const name=node('h3',p.name);if(p.archived)name.append(node('small',c.archived))
      const controls=node('div');controls.className='resume-actions'
      const addVersion=action(c.newVersion,()=>editVersion(p),'add-version-'+p.id)
      if(!p.archived)controls.append(addVersion)
      controls.append(action(c.rename,()=>editProfile(p),'profile-'+p.id),action(p.archived?c.restore:c.archive,()=>void mutate(()=>saveRole(p,p.name,!p.archived),'profile-'+p.id)))
      header.append(name,controls);block.append(header)
      const versions=catalog().versions.filter(v=>v.profile_id===p.id)
      if(!versions.length)block.append(node('p',c.noVersions))
      for(const v of versions){
        const row=node('div');row.className='resume-version';row.dataset.resumeVersion=String(v.id)
        const doc=node('span');doc.className='resume-doc';doc.innerHTML=icon('profiles')
        const info=node('div');info.className='resume-version-info';const title=node('b',v.label)
        const detail=node('small',[v.has_pdf?'PDF · '+Math.max(1,Math.ceil(v.pdf_bytes/1024))+' '+tr('КиБ','KiB'):c.noFile,(p.archived||v.archived)?c.archived:''].filter(Boolean).join(' · '))
        info.append(title,detail)
        const actions=node('div');actions.className='resume-actions'
        actions.append(choose({kind:'version',id:v.id}))
        if(v.has_pdf||!p.archived&&!v.archived)actions.append(action(v.has_pdf?c.download:c.attach,()=>void file(v,!v.has_pdf),(v.has_pdf?'download-':'attach-')+v.id))
        actions.append(action(c.rename,()=>editVersion(p,v),'version-'+v.id))
        if(!p.archived)actions.append(action(v.archived?c.restore:c.archive,()=>void mutate(()=>saveVersion(v,v.label,!v.archived),'version-'+v.id)))
        row.append(doc,info,actions);block.append(row)
      }
      list.append(block)
    }
  }
  draw()
  return root
}
