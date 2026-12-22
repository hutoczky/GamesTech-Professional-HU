//go:build windows
// GamesTech Professional HUB R16.10.3 INTERNAL – native Win32 UI.
// All HWND creation, layout, drawing and message dispatch stay on one locked OS thread.
// Workers perform image decoding, process creation and pipe/log I/O; they never touch controls.
package main

import (
 "context"
 "fmt"
 "image"
 "image/color"
 _ "image/png"
 "io"
 "os"
 "os/exec"
 "path/filepath"
 "runtime"
 "strings"
 "sync"
 "syscall"
 "time"
 "unicode/utf8"
 "unsafe"
)

var releaseLabel = "R16.10.3 INTERNAL"
var title = "GamesTech Professional HU – "+releaseLabel+" • 15 játék"
const (
 wmDestroy=0x0002; wmSize=0x0005; wmPaint=0x000F; wmClose=0x0010; wmErase=0x0014
 wmDrawItem=0x002B; wmMeasureItem=0x002C; wmCommand=0x0111; wmTimer=0x0113
 wmCtlColorEdit=0x0133; wmCtlColorList=0x0134; wmCtlColorStatic=0x0138; wmApp=0x8001
 wmSetFont=0x0030; lbAddString=0x0180; lbSetCurSel=0x0186; lbGetCurSel=0x0188; lbSetItemHeight=0x01A0
 wsChild=0x40000000; wsVisible=0x10000000; wsTabStop=0x00010000; wsOverlapped=0x00CF0000
 wsVScroll=0x00200000; wsBorder=0x00800000
 bsOwnerDraw=0x0000000B; lbsNotify=0x0001; lbsOwnerDrawFixed=0x0010; lbsHasStrings=0x0040; lbsNoIntegralHeight=0x0100
 esAutoHScroll=0x80; esMultiLine=0x0004; esAutoVScroll=0x40; esReadOnly=0x0800
 idList=100; idPath=101; idName=102; idStatus=103; idDetail=104; idProgress=105
 idDetect=111; idBrowse=112; idInstall=113; idDiagnostics=114; idRestore=115; idExit=116; idAbout=117; idHelp=118; idPreview=119; idPreviewClose=120; idLog=121; idUpdate=122; idBanner=123; idNotice=124; idIconNotice=125
)
type game struct {id,name,version string}
var games=[]game{
 {"dune","Dune: Awakening","1.6.05.1 ELŐZETES"},
 {"honeycomb","Honeycomb","V2.1 PROFESSIONAL"},
 {"starfield","Starfield","V11.3.17 PROFESSIONAL"},
 {"subnautica2","Subnautica 2","TAR TREK • ELŐZETES"},
 {"tlc","The Last Caretaker","V2.3 PROFESSIONAL"},
 {"scrap","Scrap Mechanic","V5.4 AUTO-REPAIR"},
 {"myst4","Myst IV: Revelation","V2.2 PROFESSIONAL"},
 {"myst5","Myst V: End of Ages","V2.2 PROFESSIONAL"},
 {"7dtd","7 Days to Die","V3.2 PROFESSIONAL"},
 {"peripeteia","Peripeteia","V1.3 PROFESSIONAL"},
 {"elite","Elite Dangerous","V1.2 • ÖRÖKÖLT"},
 {"aion2","AION 2","V0.1 • ZÁROLVA"},
 {"nomad","Nomad Drive","V3 / 1307 MAGYAR SOR"},
 {"mainseq","Main Sequence Demo","V1.1 / 1439 FELIRAT"},
 {"beamng","BeamNG.drive","R99 • RÉSZLEGES"},
}
var u=syscall.NewLazyDLL("user32.dll")
var g=syscall.NewLazyDLL("gdi32.dll")
var k=syscall.NewLazyDLL("kernel32.dll")
var pCreate=u.NewProc("CreateWindowExW")
var pDef=u.NewProc("DefWindowProcW")
var pReg=u.NewProc("RegisterClassExW")
var pShow=u.NewProc("ShowWindow")
var pUpdate=u.NewProc("UpdateWindow")
var pGetMsg=u.NewProc("GetMessageW")
var pTrans=u.NewProc("TranslateMessage")
var pDispatch=u.NewProc("DispatchMessageW")
var pDestroy=u.NewProc("DestroyWindow")
var pQuit=u.NewProc("PostQuitMessage")
var pClient=u.NewProc("GetClientRect")
var pMove=u.NewProc("MoveWindow")
var pSetText=u.NewProc("SetWindowTextW")
var pGetText=u.NewProc("GetWindowTextW")
var pGetTextLen=u.NewProc("GetWindowTextLengthW")
var pSend=u.NewProc("SendMessageW")
var pPost=u.NewProc("PostMessageW")
var pEnable=u.NewProc("EnableWindow")
var pInvalidate=u.NewProc("InvalidateRect")
var pBeginPaint=u.NewProc("BeginPaint")
var pEndPaint=u.NewProc("EndPaint")
var pFill=u.NewProc("FillRect")
var pDrawText=u.NewProc("DrawTextW")
var pLoadCursor=u.NewProc("LoadCursorW")
var pTimer=u.NewProc("SetTimer")
var pKillTimer=u.NewProc("KillTimer")
var pMetrics=u.NewProc("GetSystemMetrics")
var pAdjust=u.NewProc("AdjustWindowRectEx")
var pMsgBox=u.NewProc("MessageBoxW")
var pDPI=u.NewProc("SetProcessDPIAware")
var pBrush=g.NewProc("CreateSolidBrush")
var pDelete=g.NewProc("DeleteObject")
var pSelect=g.NewProc("SelectObject")
var pTextColor=g.NewProc("SetTextColor")
var pBkColor=g.NewProc("SetBkColor")
var pBkMode=g.NewProc("SetBkMode")
var pFont=g.NewProc("CreateFontW")
var pStretch=g.NewProc("StretchDIBits")
var pGetModule=k.NewProc("GetModuleHandleW")
var pThread=k.NewProc("GetCurrentThreadId")
var pSetProp=u.NewProc("SetPropW")
var pRemoveProp=u.NewProc("RemovePropW")

type rect struct {left,top,right,bottom int32}
type point struct{x,y int32}
type msg struct {hwnd uintptr; message uint32; wparam,lparam uintptr; t uint32; pt point; private uint32}
type wndClass struct {size,style uint32; wndproc uintptr; clsExtra,wndExtra int32; instance,icon,cursor,bg uintptr; menu,class *uint16; smallIcon uintptr}
type paintStruct struct {dc uintptr; erase int32; area rect; restore,incUpdate int32; reserved [32]byte}
type measureItem struct {ctlType,ctlID,itemID,itemWidth,itemHeight uint32;itemData uintptr}
type drawItem struct {ctlType,ctlID,itemID,itemAction,itemState uint32;hwnd,dc uintptr;area rect;itemData uintptr}
type bitmapHeader struct {size uint32; width,height int32; planes,bits uint16; compression,sizeImage uint32; xppm,yppm int32; colorsUsed,colorsImportant uint32}
type bitmap struct{w,h int;data []byte}
type imageResult struct{idx int; thumbnail bool; img *bitmap; hero *bitmap}
type job struct{mode string;idx int;token uint64;cancel context.CancelFunc;out,err *tail;started time.Time}
type jobResult struct{token uint64;mode string;idx,code int;out,err string;timedOut,cancelled bool}
type tail struct{mu sync.Mutex;b []byte;file *os.File}
func (t *tail) Write(b []byte)(int,error){
 t.mu.Lock();t.b=append(t.b,b...);if len(t.b)>16384{t.b=append([]byte(nil),t.b[len(t.b)-16384:]...)};t.mu.Unlock()
 if t.file!=nil{_,_=t.file.Write(b)}
 return len(b),nil
}
func (t *tail) text()string{t.mu.Lock();defer t.mu.Unlock();return strings.ToValidUTF8(string(t.b),"�")}
type app struct{
 root,logs,powershell string;hwnd,instance,brush,font,smallFont,heroFont uintptr;thread uintptr
 controls map[int]uintptr; selected int;paths [15]string;w,h int32;canvasW,canvasH,offsetX,offsetY int32;preview bool;fontHeight,smallHeight,heroHeight int32
 thumbs [15]*bitmap;bg,hero *bitmap;bgIndex int;imgRequests chan int;images chan imageResult;results chan jobResult
 busy *job;next uint64;closing,painted,healthSent bool;status,detail string
}
var a *app
func utf(s string)*uint16{p,_:=syscall.UTF16PtrFromString(strings.ReplaceAll(s,"\x00","�"));return p}
func ptr(p *uint16)uintptr{return uintptr(unsafe.Pointer(p))}
func colorref(x uint32)uintptr{return uintptr((x>>16)&255 | (x&0xff00) | ((x&255)<<16))}
func uiThread(){t,_,_:=pThread.Call();if a!=nil&&a.thread!=0&&t!=a.thread{panic("Win32 UI thread affinity violation")}}
func send(h uintptr,m uint32,w,l uintptr)uintptr{uiThread();v,_,_:=pSend.Call(h,uintptr(m),w,l);return v}
func text(h uintptr,s string){uiThread();pSetText.Call(h,ptr(utf(s)))}
func readText(h uintptr)string{uiThread();n,_,_:=pGetTextLen.Call(h);if n>32767{return ""};b:=make([]uint16,n+1);pGetText.Call(h,uintptr(unsafe.Pointer(&b[0])),n+1);return syscall.UTF16ToString(b)}
func (x *app) setStatus(s,d string){uiThread();x.status=s;x.detail=d;text(x.controls[idStatus],s);text(x.controls[idDetail],d)}
func (x *app) label(id int,s string){text(x.controls[id],s)}
func control(class,s string,id int,style uintptr)uintptr{
 h,_,e:=pCreate.Call(0,ptr(utf(class)),ptr(utf(s)),wsChild|wsVisible|style,0,0,1,1,a.hwnd,uintptr(id),a.instance,0)
 if h==0{panic(fmt.Sprintf("control %d: %v",id,e))}
 a.controls[id]=h
 return h
}
func font(height int32,bold bool)uintptr{
 weight:=uintptr(400);if bold{weight=700}
 f,_,_:=pFont.Call(uintptr(height),0,0,0,weight,0,0,0,1,0,0,5,0,ptr(utf("Segoe UI")))
 return f
}
func (x *app) createControls(){
 uiThread()
 control("LISTBOX","",idList,wsVScroll|wsTabStop|wsBorder|lbsNotify|lbsOwnerDrawFixed|lbsHasStrings|lbsNoIntegralHeight)
 for _,game:=range games{send(x.controls[idList],lbAddString,0,ptr(utf(game.name+" – "+game.version)))}
 send(x.controls[idList],lbSetCurSel,0,0)
 control("EDIT","",idPath,wsBorder|wsTabStop|esAutoHScroll)
 control("STATIC","",idName,0)
 control("STATIC","",idStatus,0)
 control("EDIT","",idDetail,wsBorder|wsVScroll|esMultiLine|esAutoVScroll|esReadOnly)
 control("STATIC","",idProgress,0)
 control("STATIC","",idBanner,0)
 control("STATIC","",idNotice,0)
 control("STATIC","",idIconNotice,0)
 for _,b:=range []struct{id int;label string}{
  {idDetect,"AUTOMATIKUS FELISMERÉS"},{idBrowse,"TALLÓZÁS"},{idInstall,"TELEPÍTÉS"},{idDiagnostics,"ELLENŐRZÉS"},{idRestore,"VISSZAÁLLÍTÁS / ELTÁVOLÍTÁS"},{idExit,"KILÉPÉS"},{idAbout,"NÉVJEGY"},{idHelp,"SÚGÓ"},{idPreview,"KÉP ELŐNÉZET"},{idPreviewClose,"BEZÁRÁS (ESC)"},{idLog,"NAPLÓ"},{idUpdate,"FRISSÍTÉS"},
 }{control("BUTTON",b.label,b.id,wsTabStop|bsOwnerDraw)}
 x.resizeFonts(1536)
 pShow.Call(x.controls[idPreviewClose],0)
 x.selectGame(0)
 x.layout()
}
func (x *app) resizeFonts(width int32){
 fh,sh:=-18*width/1536,-15*width/1536
 if fh > -11{fh=-11};if sh > -10{sh=-10};if fh < -22{fh=-22};if sh < -18{sh=-18}
 hh:=-34*width/1536;if hh > -20{hh=-20};if hh < -42{hh=-42}
 if x.fontHeight==fh&&x.smallHeight==sh&&x.heroHeight==hh&&x.font!=0&&x.smallFont!=0&&x.heroFont!=0{return}
 oldF,oldS,oldH:=x.font,x.smallFont,x.heroFont;x.font=font(fh,true);x.smallFont=font(sh,false);x.heroFont=font(hh,true);x.fontHeight=fh;x.smallHeight=sh;x.heroHeight=hh
 for id,h:=range x.controls{f:=x.font;if id==idDetail||id==idList||id==idNotice||id==idIconNotice{f=x.smallFont};send(h,wmSetFont,f,1)}
 for _,f:=range []uintptr{oldF,oldS,oldH}{if f!=0{pDelete.Call(f)}}
}
func (x *app) layout(){
 uiThread();if len(x.controls)==0{return}
 var rc rect;pClient.Call(x.hwnd,uintptr(unsafe.Pointer(&rc)));x.w=rc.right;x.h=rc.bottom
 if x.w<1||x.h<1{return}
 x.updateCanvas();x.resizeFonts(x.canvasW)
 sx:=func(v int32)uintptr{return uintptr(v*x.canvasW/1536)}
 sy:=func(v int32)uintptr{return uintptr(v*x.canvasH/1024)}
 move:=func(id int,l,t,w,h int32){pMove.Call(x.controls[id],uintptr(x.offsetX)+sx(l),uintptr(x.offsetY)+sy(t),sx(w),sy(h),1)}
 move(idList,14,112,310,680);send(x.controls[idList],lbSetItemHeight,0,sy(62))
 move(idPreview,14,802,310,48)
 move(idName,421,102,1000,42);if visualFor(x.selected)!=nil&&x.hero!=nil{pShow.Call(x.controls[idName],0)}else if !x.preview{pShow.Call(x.controls[idName],5)}
 move(idPath,341,622,766,42)
 move(idDetect,1117,623,219,42);move(idBrowse,1345,623,163,42)
 move(idInstall,340,680,271,68);move(idDiagnostics,623,680,243,68);move(idRestore,875,680,355,68);move(idExit,1242,680,265,68)
 move(idUpdate,1045,56,145,42);move(idAbout,1200,56,122,42);move(idHelp,1333,56,120,42)
 move(idLog,593,766,124,29);move(idStatus,341,800,540,32);move(idDetail,341,833,540,80);move(idProgress,341,915,540,26)
 move(idPreviewClose,1231,42,235,49)
 bannerY:=int32(321);if x.selected==3{bannerY=292};move(idBanner,418,bannerY,288,38);move(idNotice,410,365,560,94);move(idIconNotice,402,524,190,26)
 pInvalidate.Call(x.hwnd,0,0)
}
func loadPNG(path string)*bitmap{
 f,e:=os.Open(path);if e!=nil{return nil};defer f.Close()
 cfg,_,e:=image.DecodeConfig(f);if e!=nil||cfg.Width<1||cfg.Height<1||cfg.Width>4096||cfg.Height>4096{return nil}
 if _,e=f.Seek(0,0);e!=nil{return nil};im,_,e:=image.Decode(f);if e!=nil{return nil};r:=im.Bounds()
 b:=&bitmap{w:r.Dx(),h:r.Dy(),data:make([]byte,r.Dx()*r.Dy()*4)}
 for y:=0;y<b.h;y++{for x:=0;x<b.w;x++{c:=color.NRGBAModel.Convert(im.At(r.Min.X+x,r.Min.Y+y)).(color.NRGBA);i:=4*(y*b.w+x);b.data[i]=uint8(uint16(c.B)*uint16(c.A)/255);b.data[i+1]=uint8(uint16(c.G)*uint16(c.A)/255);b.data[i+2]=uint8(uint16(c.R)*uint16(c.A)/255)}}
 return b
}
func (x *app) loadImages(){
 go func(){for i,g:=range games{im:=loadPNG(filepath.Join(x.root,"assets","thumb_"+g.id+".png"));x.images<-imageResult{idx:i,thumbnail:true,img:im};pPost.Call(x.hwnd,wmApp,0,0)}}()
 go func(){for i:=range x.imgRequests{
  im:=loadPNG(filepath.Join(x.root,"assets",games[i].id+".png"));var hero *bitmap;if visualFor(i)!=nil{hero=loadPNG(filepath.Join(x.root,"assets","visual_"+games[i].id+".png"))}
  x.images<-imageResult{idx:i,img:im,hero:hero};pPost.Call(x.hwnd,wmApp,0,0)
 }}()
}
func (x *app) requestImage(i int){select{case <-x.imgRequests:default:};select{case x.imgRequests<-i:default:}}
func (x *app) selectGame(i int){
 if i<0||i>=len(games)||x.busy!=nil{return}
 x.selected=i;x.bg=nil;x.hero=nil;x.bgIndex=-1;pRemoveProp.Call(x.hwnd,ptr(utf("GamesTechImageReady")));pRemoveProp.Call(x.hwnd,ptr(utf("GamesTechHeroReady")))
 x.label(idName,games[i].name+"   /   "+games[i].version);x.label(idPath,x.paths[i])
 switch games[i].id{
 case "dune":x.setStatus("Dune 1.6.05.1 előzetes","Steam build 27483329 / 27415414.")
 case "aion2":x.setStatus("AION 2 – telepítés zárolva","A korábbi L10NString.dat a kliensen összeomlást okozott.")
 case "beamng":x.setStatus("BeamNG – részleges magyarítás","30 343 magyar rekord. A fordítás nem teljes.")
 default:x.setStatus("Készen áll.","Az automatikus felismerés csak gombnyomásra indul.")
 }
 x.refreshBadges();x.layout();x.requestImage(i);pInvalidate.Call(x.hwnd,0,0)
}
func (x *app) refreshBadges(){
 showBanner,showNotice:=true,true
 switch games[x.selected].id{
 case "dune":x.label(idBanner,"1.6.05.1 – ELŐZETES");x.label(idNotice,"Steam build 27483329 / 27415414.\r\nMás buildre nem telepíthető.\r\nJátékpróba szükséges.")
 case "subnautica2":x.label(idBanner,"TAR TREK – ELŐZETES");x.label(idNotice,"6 627 feldolgozott rekord.\r\nIoStore tesztkiadás.\r\nJátékpróba szükséges.")
 case "beamng":showBanner=false;showNotice=false
 case "scrap":x.label(idBanner,"V5.4 – AUTO-REPAIR");showNotice=false
 default:showBanner=false;showNotice=false
 }
 x.label(idIconNotice,"Előzetes")
 if x.preview{showBanner=false;showNotice=false}
 visible:=func(id int,ok bool){state:=uintptr(0);if ok{state=5};pShow.Call(x.controls[id],state)}
 visible(idBanner,showBanner);visible(idNotice,showNotice);visible(idIconNotice,showNotice)
}
func fill(dc uintptr,r rect,c uint32){b,_,_:=pBrush.Call(colorref(c));pFill.Call(dc,uintptr(unsafe.Pointer(&r)),b);pDelete.Call(b)}
func drawText(dc uintptr,r rect,s string,format uintptr,f uintptr,c uint32){
 pSelect.Call(dc,f);pBkMode.Call(dc,1);pTextColor.Call(dc,colorref(c));pDrawText.Call(dc,ptr(utf(s)),uintptr(^uint32(0)),uintptr(unsafe.Pointer(&r)),format)
}
func blit(dc uintptr,r rect,b *bitmap,fit bool){
 if b==nil||len(b.data)==0{return}
 w,h:=r.right-r.left,r.bottom-r.top
 if w<=0||h<=0{return}
 if fit{if int64(w)*int64(b.h)>int64(h)*int64(b.w){nw:=int32(int64(h)*int64(b.w)/int64(b.h));r.left+=(w-nw)/2;w=nw}else{nh:=int32(int64(w)*int64(b.h)/int64(b.w));r.top+=(h-nh)/2;h=nh}}
 bi:=bitmapHeader{size:40,width:int32(b.w),height:-int32(b.h),planes:1,bits:32}
 pStretch.Call(dc,uintptr(r.left),uintptr(r.top),uintptr(w),uintptr(h),0,0,uintptr(b.w),uintptr(b.h),uintptr(unsafe.Pointer(&b.data[0])),uintptr(unsafe.Pointer(&bi)),0,0xCC0020)
 runtime.KeepAlive(b)
}
// One uniform canvas shared by the background, native child controls and game art.
func (x *app) updateCanvas(){
 if int64(x.w)*1024<=int64(x.h)*1536{x.canvasW=x.w;x.canvasH=int32(int64(x.w)*1024/1536)}else{x.canvasH=x.h;x.canvasW=int32(int64(x.h)*1536/1024)}
 if x.canvasW<1{x.canvasW=1};if x.canvasH<1{x.canvasH=1};x.offsetX=(x.w-x.canvasW)/2;x.offsetY=(x.h-x.canvasH)/2
}
func (x *app) rr(l,t,w,h int32)rect{return rect{x.offsetX+l*x.canvasW/1536,x.offsetY+t*x.canvasH/1024,x.offsetX+(l+w)*x.canvasW/1536,x.offsetY+(t+h)*x.canvasH/1024}}
func (x *app) panel(dc uintptr,l,t,w,h int32,base,edge uint32){fill(dc,x.rr(l,t,w,h),edge);fill(dc,x.rr(l+2,t+2,w-4,h-4),base)}
func (x *app) accent(dc uintptr,l,t,w,h int32,c uint32){
 for _,r:=range []rect{x.rr(l,t,w,2),x.rr(l,t+h-2,w,2),x.rr(l,t,2,h),x.rr(l+w-2,t,2,h),x.rr(l+4,t+4,30,3),x.rr(l+4,t+4,3,30),x.rr(l+w-34,t+4,30,3),x.rr(l+w-7,t+4,3,30),x.rr(l+4,t+h-7,30,3),x.rr(l+4,t+h-34,3,30),x.rr(l+w-34,t+h-7,30,3),x.rr(l+w-7,t+h-34,3,30)}{fill(dc,r,c)}
}
type visualCard struct{idx int;accent uint32;theme,note string}
var visualCards=[]visualCard{{10,0x68BFFF,"ŰRREPÜLÉS • FELFEDEZÉS","V1.2 • ÖRÖKÖLT"},{12,0xFFBC62,"LAKÓAUTÓ • UTAZÁS • TÚLÉLÉS","V3 • 1307 magyar sor"},{14,0xFFA64C,"JÁRMŰVEK • PÁLYÁK • SZIMULÁCIÓ","R99 • 30 343 magyar rekord (részleges)"}}
func visualFor(i int)*visualCard{if games[i].id=="planet"{return nil};for n:=range visualCards{if visualCards[n].idx==i{return &visualCards[n]}};return nil}
func (x *app) labelAt(dc uintptr,l,t,w,h int32,s string,f uintptr,c uint32){drawText(dc,x.rr(l,t,w,h),s,0x20|0x4|0x8000,f,c)}
func (x *app) renderVisual(dc uintptr,v *visualCard){
 x.panel(dc,325,110,1197,469,0x071624,0x2A7088);x.accent(dc,325,110,1197,469,v.accent)
 x.panel(dc,345,134,442,395,0x091B29,0x214459);fill(dc,x.rr(345,134,5,395),v.accent)
 x.labelAt(dc,367,151,405,34,"GAMESTECH PROFESSIONAL HU",x.smallFont,0x9DE8F6)
 x.labelAt(dc,367,193,407,50,games[x.selected].name,x.heroFont,0xF5FBFF)
 x.labelAt(dc,367,245,405,31,"MAGYAR FORDÍTÁS TELEPÍTŐ",x.font,v.accent)
 x.panel(dc,367,287,389,39,0x07131E,v.accent);x.labelAt(dc,379,291,365,31,v.note,x.smallFont,0xFFFFFF)
 x.labelAt(dc,367,338,403,34,v.theme,x.smallFont,0xFFFFFF);fill(dc,x.rr(367,385,388,1),0x29617A)
 if x.selected==10{x.labelAt(dc,367,395,405,34,"Windows CP1250 / UTF-8",x.font,0xC3E8F2);x.labelAt(dc,367,431,405,34,"Linux: meglévő Proton / Wine",x.smallFont,0x9EC9DA)}else{x.labelAt(dc,367,395,405,34,"Windows / Linux",x.font,0xC3E8F2);x.labelAt(dc,367,431,405,34,"Ellenőrizhető telepítés és visszaállítás",x.smallFont,0x9EC9DA)}
 if x.selected==10{x.labelAt(dc,367,472,405,32,"BEÁGYAZOTT PYTHON 3.11 • KIVÉTEL",x.smallFont,v.accent)}else{x.labelAt(dc,367,472,405,32,"KÖZÖSSÉGI FORDÍTÁS",x.smallFont,v.accent)}
 x.panel(dc,802,134,697,396,0x04101A,0x28586E);blit(dc,x.rr(808,140,685,384),x.hero,true);x.accent(dc,802,134,697,396,v.accent)
 if x.hero==nil{x.labelAt(dc,875,305,580,60,"Játékkép nem érhető el",x.font,0xAEC6D4)}
 x.labelAt(dc,808,535,685,34,"JÁTÉK IHLETTE ILLUSZTRÁCIÓ • ELŐNÉZET",x.smallFont,0x8CDFEB)
 x.panel(dc,740,766,770,140,0x071624,0x2A7088);x.accent(dc,740,766,770,140,v.accent);fill(dc,x.rr(757,790,5,82),v.accent)
 x.labelAt(dc,775,792,455,34,games[x.selected].name,x.font,0xFFFFFF);x.labelAt(dc,775,826,455,34,v.theme,x.smallFont,v.accent)
 blit(dc,x.rr(1266,774,237,124),x.hero,true)
}
func (x *app) render(dc uintptr){
 rc:=rect{0,0,x.w,x.h};fill(dc,rc,0x020A13);x.updateCanvas()
 if x.preview{r:=x.rr(45,105,1446,840);if visualFor(x.selected)!=nil&&x.hero!=nil{blit(dc,r,x.hero,true)}else{blit(dc,r,x.bg,true)}}else{
  blit(dc,x.rr(0,0,1536,1024),x.bg,true);if games[x.selected].id=="planet"{x.panel(dc,325,110,1197,469,0x071624,0x2A7088);x.labelAt(dc,370,180,1050,70,"THE PLANET CRAFTER",x.heroFont,0xF5FBFF);x.labelAt(dc,370,270,1050,45,"MAGYAR FORDÍTÁS  •  STEAM V2.210",x.font,0x9DE8F6);x.labelAt(dc,370,390,1050,50,"Natív, ellenőrzött Unity TextAsset telepítés",x.font,0xFFFFFF)};if v:=visualFor(x.selected);v!=nil&&x.hero!=nil{x.renderVisual(dc,v)};if x.selected==3{x.accent(dc,325,110,1197,469,0x37B9E8)}
 }
}
func (x *app) paint(){
 var ps paintStruct;dc,_,_:=pBeginPaint.Call(x.hwnd,uintptr(unsafe.Pointer(&ps)));defer pEndPaint.Call(x.hwnd,uintptr(unsafe.Pointer(&ps)))
 x.render(dc)
}
func (x *app) drawItem(di *drawItem)uintptr{
 if di==nil{return 0}
 dc,r:=di.dc,di.area
 if di.ctlID==idList{
  i:=int(di.itemID);if i<0||i>=len(games){return 1}
  bg:=uint32(0x061D2D);if di.itemState&1!=0{bg=0x4C350D}
  fill(dc,r,bg);h:=r.bottom-r.top;thumbW:=h*3/2;tr:=rect{r.left+4,r.top+3,r.left+thumbW,r.bottom-3};blit(dc,tr,x.thumbs[i],true)
  name:=rect{r.left+thumbW+5,r.top+2,r.right-4,r.top+h/2};ver:=rect{name.left,r.top+h/2,r.right-4,r.bottom-2}
  drawText(dc,name,games[i].name,0x20|0x4|0x8000,x.smallFont,0xFFFFFF);drawText(dc,ver,games[i].version,0x20|0x4|0x8000,x.smallFont,0xB1F2FF)
  return 1
 }
 if di.ctlType==4 {
  c:=uint32(0x08324A);fg:=uint32(0xF5FAFF);if di.ctlID==idInstall{c=0x6E420A};if di.itemState&1!=0{c=0x16465E};if di.itemState&4!=0{c=0x202B32;fg=0x9DA7AE}
  fill(dc,r,0x29A8D4);rr:=rect{r.left+2,r.top+2,r.right-2,r.bottom-2};fill(dc,rr,c)
  drawText(dc,rr,readText(di.hwnd),0x1|0x4|0x20|0x8000,x.smallFont,fg);return 1
 }
 return 0
}
func (x *app) previewToggle(show bool){
 if show&&x.busy!=nil{return};x.preview=show
 for id,h:=range x.controls{if (show&&id==idPreviewClose)||(!show&&id!=idPreviewClose){pShow.Call(h,5)}else{pShow.Call(h,0)}}
 x.refreshBadges();x.layout();pInvalidate.Call(x.hwnd,0,0)
}
func confirm(s,caption string,flags uintptr)bool{v,_,_:=pMsgBox.Call(a.hwnd,ptr(utf(s)),ptr(utf(caption)),flags);return v==6}
func (x *app) startMode(mode string){
 if x.busy!=nil{
  if mode=="auto"&&x.busy.cancel!=nil{x.busy.cancel();x.setStatus("Keresés megszakítása…","A keresőfolyamat biztonságos leállítása.")}
  return
 }
 path:=strings.TrimSpace(readText(x.controls[idPath]))
 if mode=="auto"||mode=="browse"{x.startJob(mode,"");return}
 if games[x.selected].id=="aion2"{x.setStatus("AION 2 – telepítés zárolva.","");return}
 if path==""||strings.Contains(path,"\""){x.setStatus("Előbb válassz játékmappát.","");return}
 if games[x.selected].id=="dune"&&mode=="install"&&!confirm("Dune 1.6.05.1 előzetes. Steam build 27483329 / 27415414. Zárd be a játékot. Folytatod?","GamesTech Dune 1.6",0x34){return}
 x.startJob(mode,filepath.Clean(path))
}
func (x *app) startJob(mode,path string){
 if x.busy!=nil{return};x.next++
 j:=&job{mode:mode,idx:x.selected,token:x.next,out:&tail{},err:&tail{},started:time.Now()}
 ctx:=context.Background()
 if mode=="auto"||mode=="resolve"{ctx,j.cancel=context.WithTimeout(ctx,30*time.Second)}else if mode=="browse"{ctx,j.cancel=context.WithCancel(ctx)}
 x.busy=j;x.setStatus("Művelet folyamatban...","A keresés, ellenőrzés és kibontás külön folyamatban fut.")
 x.label(idProgress,"Folyamatban…")
 for _,id:=range []int{idList,idPath,idBrowse,idInstall,idDiagnostics,idRestore,idPreview,idUpdate}{pEnable.Call(x.controls[id],0)}
 if j.cancel==nil{pEnable.Call(x.controls[idDetect],0)}else{pEnable.Call(x.controls[idDetect],1)}
 go x.runJob(ctx,j,path)
}
func (x *app) runJob(ctx context.Context,j *job,path string){
 res:=jobResult{token:j.token,mode:j.mode,idx:j.idx,code:126}
 script:="gamestech_worker_windows.ps1";args:=[]string{"-GameId",games[j.idx].id,"-Action",j.mode,"-Game",path}
 if j.mode=="auto"{script="gamestech_detect_windows.ps1";args=[]string{"-Id",games[j.idx].id}}
 if j.mode=="browse"{script="gamestech_browse_windows.ps1";args=nil}
 full:=append([]string{"-NoProfile","-NonInteractive","-STA","-ExecutionPolicy","Bypass","-File",filepath.Join(x.root,script)},args...)
 if e:=os.MkdirAll(x.logs,0700);e==nil{tag:=games[j.idx].id+"_"+time.Now().Format("20060102_150405.000000000")+"_"+fmt.Sprint(os.Getpid())+"_"+fmt.Sprint(j.token);j.out.file,_=os.OpenFile(filepath.Join(x.logs,tag+".out.log"),os.O_CREATE|os.O_WRONLY|os.O_EXCL,0600);j.err.file,_=os.OpenFile(filepath.Join(x.logs,tag+".err.log"),os.O_CREATE|os.O_WRONLY|os.O_EXCL,0600)}else{_,_=j.err.Write([]byte("Naplómappa: "+e.Error()+"\n"))}
 cmd:=exec.CommandContext(ctx,x.powershell,full...);if j.mode=="update"{cmd=exec.CommandContext(ctx,filepath.Join(x.root,"gamestech-hu-native.exe"),"update","--root",x.root,"--platform","windows","--parent-pid",fmt.Sprint(os.Getpid()))}else if games[j.idx].id=="planet"&&j.mode!="browse"{native:=filepath.Join(x.root,"gamestech-hu-native.exe");if j.mode=="auto"{cmd=exec.CommandContext(ctx,native,"planet-detect")}else if j.mode=="resolve"{cmd=exec.CommandContext(ctx,native,"planet-resolve","--path",path)}else{cmd=exec.CommandContext(ctx,native,"planet",j.mode,"--game",path,"--component",filepath.Join(x.root,"KULON_TELEPITO","PlanetCrafter"))}};cmd.Dir=x.root;cmd.SysProcAttr=&syscall.SysProcAttr{HideWindow:true,CreationFlags:0x08000000};cmd.WaitDelay=2*time.Second;cmd.Stdin=nil;cmd.Stdout=j.out;cmd.Stderr=j.err
 e:=cmd.Run();if e==nil{res.code=0}else if ex,ok:=e.(*exec.ExitError);ok{res.code=ex.ExitCode()}else{_,_=j.err.Write([]byte(e.Error()+"\n"))}
 if j.out.file!=nil{j.out.file.Close()};if j.err.file!=nil{j.err.file.Close()}
 res.out=j.out.text();res.err=j.err.text();res.timedOut=ctx.Err()==context.DeadlineExceeded;res.cancelled=ctx.Err()==context.Canceled
 if j.cancel!=nil{j.cancel()}
 x.results<-res;pPost.Call(x.hwnd,wmApp,0,0)
}
func tailLines(s string,limit int)string{
 s=strings.TrimSpace(strings.ReplaceAll(s,"\r\n","\n"));if s==""{return ""}
 l:=strings.Split(s,"\n");if len(l)>limit{l=l[len(l)-limit:]};return strings.Join(l," / ")
}
func lastLine(s string)string{s=strings.TrimSpace(strings.ReplaceAll(s,"\r\n","\n"));if i:=strings.LastIndexByte(s,'\n');i>=0{s=s[i+1:]};return strings.TrimSpace(s)}
func (x *app) finishJob(r jobResult){
 if x.busy==nil||x.busy.token!=r.token{return}
 x.busy=nil
 for _,id:=range []int{idList,idPath,idBrowse,idInstall,idDiagnostics,idRestore,idPreview,idUpdate,idDetect}{pEnable.Call(x.controls[id],1)}
 x.label(idProgress,"")
 if x.closing{pDestroy.Call(x.hwnd);return}
 if r.timedOut{x.setStatus("A keresés időkorlátja lejárt.","Tallózd közvetlenül a játék mappáját. A HUB használható.");return}
 if r.cancelled{x.setStatus("Keresés megszakítva.","A HUB használható.");return}
 if r.mode=="update"{if r.code==0&&lastLine(r.out)=="GAMESTECH_UPDATE_HANDOFF_READY"{x.setStatus("Frissítés átadva","A natív segéd ellenőrzi az új grafikus alkalmazást.");pDestroy.Call(x.hwnd);return};if r.code==0{x.setStatus("Frissítés ellenőrizve",lastLine(r.out))}else{x.setStatus("Frissítési hiba",tailLines(r.err+"\n"+r.out,5))};return}
 if r.mode=="browse"{if r.code==0&&lastLine(r.out)!=""{x.startJob("resolve",lastLine(r.out));return};x.setStatus("Tallózás megszakítva.",tailLines(r.err,3));return}
 if r.mode=="auto"||r.mode=="resolve"{
  found:=lastLine(r.out)
  if r.code==0&&found!=""&&utf8.ValidString(found){x.paths[r.idx]=found;if r.idx==x.selected{x.label(idPath,found)};x.setStatus("Játékmappa megtalálva",found)}else{x.setStatus("Nincs egyértelmű találat",tailLines(r.err,5)+" – Tallózás használható.")}
  return
 }
 d:=tailLines(r.out,5)+" "+tailLines(r.err,5)
 if r.code!=0{x.setStatus(fmt.Sprintf("Műveleti hiba (%d)",r.code),d)}else if r.mode=="install"{x.setStatus("Fordítás telepítve","")}else if games[r.idx].id=="dune"&&r.mode!="restore"{x.setStatus("Dune: játékpróba szükséges",d)}else{x.setStatus("Művelet befejeződött",d)}
}
func (x *app) pump(){
 for {select{case im:=<-x.images:
  if im.thumbnail{x.thumbs[im.idx]=im.img;pInvalidate.Call(x.controls[idList],0,0)}else if im.idx==x.selected{x.bg=im.img;x.hero=im.hero;x.bgIndex=im.idx;if im.img!=nil{pSetProp.Call(x.hwnd,ptr(utf("GamesTechImageReady")),uintptr(im.idx+1))};if im.hero!=nil{pSetProp.Call(x.hwnd,ptr(utf("GamesTechHeroReady")),uintptr(im.idx+1))};x.layout();pInvalidate.Call(x.hwnd,0,0)}
 case result:=<-x.results:x.finishJob(result)
 default:return}}
}
func (x *app) tick(){
 x.pump();x.health();if x.busy==nil{return}
 j:=x.busy;recent:=tailLines(j.out.text(),3);if recent!=""&&recent!=x.detail{x.detail=recent;x.label(idDetail,recent)}
 x.label(idProgress,fmt.Sprintf("Folyamatban: %d mp",int(time.Since(j.started).Seconds())))
}
func (x *app) close(){if x.busy!=nil{if x.busy.cancel!=nil{x.closing=true;x.busy.cancel();return};x.setStatus("Művelet folyamatban","A biztonságos befejezésig az ablak nyitva marad.");return};pDestroy.Call(x.hwnd)}
func (x *app) logFolder(){go func(){if info,e:=os.Stat(x.logs);e==nil&&info.IsDir(){_ = exec.Command(filepath.Join(os.Getenv("SystemRoot"),"explorer.exe"),x.logs).Start()}}()}
func (x *app) update(){x.startJob("update","")}
func (x *app) health(){
 if x.healthSent||!x.painted{return}
 path,token:=os.Getenv("GAMESTECH_UPDATE_HEALTH_PATH"),os.Getenv("GAMESTECH_UPDATE_HEALTH_TOKEN")
 if path==""||len(token)!=64{return}
 for _,ch:=range token{if !((ch>='0'&&ch<='9')||(ch>='a'&&ch<='f')){return}}
 if filepath.Base(path)!="new-gui.health"&&filepath.Base(path)!="health"{return}
 if _,err:=os.Stat(path);!os.IsNotExist(err){return}
 f,err:=os.CreateTemp(filepath.Dir(path),".gui-health-");if err!=nil{return}
 name:=f.Name();_,err=fmt.Fprintf(f,"%s\n%d\n",token,os.Getpid());if err==nil{err=f.Sync()};closeErr:=f.Close()
 if err!=nil||closeErr!=nil{_ = os.Remove(name);return}
 if os.Rename(name,path)!=nil{_ = os.Remove(name);return};x.healthSent=true
}
func wndProc(h uintptr,m uint32,w,l uintptr)uintptr{
 uiThread()
 if a==nil{v,_,_:=pDef.Call(h,uintptr(m),w,l);return v}
 switch m{
 case wmErase:return 1
 case wmSize:if a.hwnd!=0{a.layout()};return 0
 case wmPaint:if a.hwnd!=0{a.paint();a.painted=true;return 0}
 case 0x0318:if a.hwnd!=0&&w!=0{a.render(w);return 0}
 case wmMeasureItem:if l!=0{q:=(*measureItem)(unsafe.Pointer(l));if q.ctlID==idList{q.itemHeight=62;return 1}}
 case wmDrawItem:if len(a.controls)>0&&l!=0{return a.drawItem((*drawItem)(unsafe.Pointer(l)))}
 case wmCtlColorEdit,wmCtlColorList,wmCtlColorStatic:if a.brush!=0{pTextColor.Call(w,colorref(0xFFFFFF));pBkColor.Call(w,colorref(0x051A28));return a.brush}
 case wmTimer:if a.hwnd!=0{a.tick()};return 0
 case wmApp:if a.hwnd!=0{a.pump()};return 0
 case wmCommand:
  id:=int(w&0xffff);notification:=int((w>>16)&0xffff)
  if id==idList{if notification==1||notification==2{i:=int(send(a.controls[idList],lbGetCurSel,0,0));a.selectGame(i);if notification==2{a.previewToggle(true)}};return 0}
  if notification!=0{return 0}
  switch id{
  case idDetect:a.startMode("auto");case idBrowse:a.startMode("browse");case idInstall:a.startMode("install");case idDiagnostics:a.startMode("diagnostics");case idRestore:a.startMode("restore");case idExit:a.close();case idPreview:a.previewToggle(true);case idPreviewClose:a.previewToggle(false)
  case idAbout:pMsgBox.Call(a.hwnd,ptr(utf("GamesTech Professional HU "+releaseLabel+" – natív Win32. Windows és Linux. A fordítások változatlanok; az AION 2 zárolva.")),ptr(utf("Névjegy")),0x40)
  case idHelp:pMsgBox.Call(a.hwnd,ptr(utf("Válassz játékot, majd Automatikus felismerés vagy Tallózás. A keresés második kattintásra megszakítható. A kiválasztott játékot a buildvédelem ellenőrzi. Az AION 2 biztonsági okból zárolva.")),ptr(utf("Súgó")),0x40)
  case idLog:a.logFolder();case idUpdate:if a.busy==nil{a.update()}
  };return 0
 case wmClose:a.close();return 0
 case wmDestroy:pRemoveProp.Call(h,ptr(utf("GamesTechUIThread")));pRemoveProp.Call(h,ptr(utf("GamesTechImageReady")));pRemoveProp.Call(h,ptr(utf("GamesTechHeroReady")));pKillTimer.Call(h,1);pQuit.Call(0);return 0
 }
 v,_,_:=pDef.Call(h,uintptr(m),w,l);return v
}

func main(){
 if len(os.Args)>=2&&os.Args[1]=="--planet"{games=[]game{{"planet","The Planet Crafter","Steam v2.210 • V1.2"}};title="GamesTech – The Planet Crafter "+releaseLabel}
 runtime.LockOSThread()
 defer runtime.UnlockOSThread()
 exe,e:=os.Executable();if e!=nil{return}
 root:=filepath.Dir(exe);base:=os.Getenv("LOCALAPPDATA");if base==""{base=os.TempDir()};if games[0].id=="planet"{base=filepath.Join(base,"GamesTechPlanet")}
 systemRoot:=os.Getenv("SystemRoot");if systemRoot==""{systemRoot="C:\\Windows"}
 thread,_,_:=pThread.Call()
 pDPI.Call()
 inst,_,_:=pGetModule.Call(0)
 brush,_,_:=pBrush.Call(colorref(0x051A28))
 a=&app{root:root,logs:filepath.Join(base,"GamesTech","HUHub","Logs"),powershell:filepath.Join(systemRoot,"System32","WindowsPowerShell","v1.0","powershell.exe"),instance:inst,thread:thread,brush:brush,controls:make(map[int]uintptr),bgIndex:-1,imgRequests:make(chan int,1),images:make(chan imageResult,64),results:make(chan jobResult,8)}
 className:=utf("GamesTechNativeWin32R16103");cursor,_,_:=pLoadCursor.Call(0,32512)
 wc:=wndClass{size:uint32(unsafe.Sizeof(wndClass{})),style:3,wndproc:syscall.NewCallback(wndProc),instance:inst,cursor:cursor,bg:brush,class:className}
 if v,_,_:=pReg.Call(uintptr(unsafe.Pointer(&wc)));v==0{return}
 sw,_,_:=pMetrics.Call(0);sh,_,_:=pMetrics.Call(1);cw,ch:=int32(1536),int32(1024)
 if int32(sw)-70<cw{cw=int32(sw)-70};if int32(sh)-100<ch{ch=int32(sh)-100};if cw<760{cw=760};if ch<500{ch=500}
 bounds:=rect{0,0,cw,ch};pAdjust.Call(uintptr(unsafe.Pointer(&bounds)),wsOverlapped,0,0)
 h,_,_:=pCreate.Call(0,ptr(className),ptr(utf(title)),wsOverlapped,uintptr((int32(sw)-(bounds.right-bounds.left))/2),uintptr((int32(sh)-(bounds.bottom-bounds.top))/2),uintptr(bounds.right-bounds.left),uintptr(bounds.bottom-bounds.top),0,0,inst,0)
 if h==0{return};a.hwnd=h;pSetProp.Call(h,ptr(utf("GamesTechUIThread")),thread)
 a.createControls();a.loadImages();if notice:=os.Getenv("GAMESTECH_UPDATE_NOTICE");notice!=""{a.setStatus(notice,"")}
 pTimer.Call(h,1,100,0);pShow.Call(h,5);pUpdate.Call(h);if len(os.Args)==2&&os.Args[1]=="--open-update"{a.update()}
 var m msg
 for {r,_,_:=pGetMsg.Call(uintptr(unsafe.Pointer(&m)),0,0,0);if int32(r)<=0{break};if m.message==0x0100&&a.preview&&m.wparam==27{a.previewToggle(false);continue};pTrans.Call(uintptr(unsafe.Pointer(&m)));pDispatch.Call(uintptr(unsafe.Pointer(&m)))}
 for _,f:=range []uintptr{a.font,a.smallFont,a.heroFont,a.brush}{if f!=0{pDelete.Call(f)}}
}
var _ io.Writer=(*tail)(nil)

