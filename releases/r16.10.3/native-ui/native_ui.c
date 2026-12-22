#define _XOPEN_SOURCE 700
// GamesTech HU HUB R14.8 – Accessibile text / verified R14.4 backends + Scrap AutoRepair/Python3152 + Nomad V3 + Sub2 Experimental v2.5 – native X11 graphical frontend.
// Uses original GamesTech 1536x1024 assets; all actions run as subprocesses.
// No background game scans; no game files touched by this executable.
#define _POSIX_C_SOURCE 200809L
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/keysym.h>
#include <png.h>
#include <unistd.h>
#include <sys/wait.h>
#include <sys/types.h>
#include <sys/select.h>
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <locale.h>
#include <limits.h>
#include <signal.h>
#include <time.h>
#include <sys/stat.h>

#ifndef GT_RELEASE_LABEL
#define GT_RELEASE_LABEL "R16.10.3 INTERNAL"
#endif
#define W 1536
#define H 1024
#define MAXG 15

typedef struct { const char* id;const char* name;const char* ver; const char* appid; const char* marker; } Game;
static Game games[MAXG] = {
 {"dune","Dune: Awakening","V1.6 ELŐZETES","1172710","DuneSandbox/Content/Paks"},
 {"honeycomb","Honeycomb","V2.1 PROFESSIONAL","1510440","Honeycomb/Content/Paks"},
 {"starfield","Starfield","V11.3.17 / HU PRO","1716740","Starfield.exe"},
 {"subnautica2","Subnautica 2","TAR TREK ELŐZETES","1962700","Subnautica2/Content/Paks"},
 {"tlc","The Last Caretaker","V2.3 PROFESSIONAL","1783560","Voyage/Content/Paks"},
 {"scrap","Scrap Mechanic","V5.4 AUTO-REPAIR","387990","Data/Gui/Language/English"},
 {"myst4","Myst IV: Revelation","V2.2 PROFESSIONAL","","data/english/data.m4b"},
 {"myst5","Myst V: End of Ages","V2.2 PROFESSIONAL","","dat"},
 {"7dtd","7 Days to Die","V3.2 PROFESSIONAL","251570","7DaysToDie.exe"},
 {"peripeteia","Peripeteia","V1.3 PROFESSIONAL","1437760","Peripeteia.exe"},
 {"elite","Elite Dangerous","V1.2 • ÖRÖKÖLT","359320","Products"},
 {"aion2","AION 2","V0.1 / ZÁROLVA","3393110","Aion2/Content"},
 {"nomad","Nomad Drive","V3 / 1307 SOR","2223980","Nomad Drive.exe"},
 {"mainseq","Main Sequence Demo","V1.1 / 1439 SOR","3640620","Windows/MainSequence/Content/Paks"},
 {"beamng","BeamNG.drive","V1.0 ELŐZETES","284160","locales/translations/en-US"}
};

static Display* d;
static Window win;
static GC gc;
static Visual* visual;
static int depth,winw=W,winh=H,canvasw=W,canvash=H,offsetx=0,offsety=0;
static int font_scale_width=0;
static XFontSet f_title=NULL,f_body=NULL,f_small=NULL,f_condensed=NULL,f_hero=NULL;
static XFontStruct *fallback=NULL;
static char root[PATH_MAX],state[PATH_MAX],logpath[PATH_MAX];
static char paths[MAXG][PATH_MAX];
static char status_line[512]="Készen áll.";
static char detail_line[2000]="Az automatikus keresés csak gombnyomásra indul. A telepítő a frissített fordítómodult használja.";
static int selected=0,scrolloff=0,busy=0,mode=0,shutdown_requested=0,painted=0,health_sent=0,game_count=MAXG,planet_mode=0;
static pid_t child=0;
static char child_action[32]={0};
static int bg_index=-1;

typedef struct { uint32_t* pixels;int w,h; } Image;
static Image bg={0},hero={0}, thumbs[MAXG]={0};

static unsigned long rgb(unsigned int c) {
 // Default Bazzite/XWayland TrueColor RGB 0xRRGGBB; respect masks.
 unsigned int r=(c>>16)&255,g=(c>>8)&255,b=c&255;
 unsigned long out=0;
 unsigned long masks[3]={visual->red_mask,visual->green_mask,visual->blue_mask};
 unsigned int vals[3]={r,g,b};
 for(int i=0;i<3;i++){
  unsigned long m=masks[i];int shift=0; if(!m)continue;
  while((m&1)==0){shift++;m>>=1;}
  unsigned long v=((unsigned long)vals[i]*m+127)/255;
  out|=(v<<shift)&masks[i];
 }
 return out;
}
static void color(unsigned int rgbval){XSetForeground(d,gc,rgb(rgbval));}
static void box(int x,int y,int w,int h,unsigned int col){color(col);XFillRectangle(d,win,gc,x,y,(unsigned int)w,(unsigned int)h);}
static void border(int x,int y,int w,int h,unsigned int col){color(col);XDrawRectangle(d,win,gc,x,y,(unsigned int)w,(unsigned int)h);}
// One uniform canvas; keep original artwork and hit regions aligned at all aspect ratios.
static void update_canvas(void){
 if((long long)winw*H<=(long long)winh*W){canvasw=winw;canvash=(int)((long long)winw*H/W);}else{canvash=winh;canvasw=(int)((long long)winh*W/H);}
 if(canvasw<1)canvasw=1;if(canvash<1)canvash=1;offsetx=(winw-canvasw)/2;offsety=(winh-canvash)/2;
}
static int Sx(int x){return x*canvasw/W;}
static int Sy(int y){return y*canvash/H;}
static int Px(int x){return offsetx+Sx(x);}
static int Py(int y){return offsety+Sy(y);}
static void rectscale(int x,int y,int w,int h,unsigned int fill,unsigned int edge){box(Px(x),Py(y),Sx(w),Sy(h),fill);border(Px(x),Py(y),Sx(w),Sy(h),edge);}
static void linescale(int x1,int y1,int x2,int y2,unsigned int col){color(col);XDrawLine(d,win,gc,Px(x1),Py(y1),Px(x2),Py(y2));}
static void frameaccent(int x,int y,int w,int h,unsigned int accent){
 border(Px(x),Py(y),Sx(w),Sy(h),accent);border(Px(x+3),Py(y+3),Sx(w-6),Sy(h-6),0x1b4058);
 for(int i=0;i<2;i++){int a=i*3;linescale(x+a,y+31,x+a,y+a,accent);linescale(x+a,y+a,x+31,y+a,accent);linescale(x+w-a,y+31,x+w-a,y+a,accent);linescale(x+w-a,y+a,x+w-31,y+a,accent);linescale(x+a,y+h-31,x+a,y+h-a,accent);linescale(x+a,y+h-a,x+31,y+h-a,accent);linescale(x+w-a,y+h-31,x+w-a,y+h-a,accent);linescale(x+w-a,y+h-a,x+w-31,y+h-a,accent);}
}
// X11 core fallback fonts are 8-bit. Convert UTF-8 Hungarian letters to
// ISO-8859-2 rather than showing stray Ã/! glyphs when a fontset is missing.
static void latin2text(const char *s,char *out,size_t capacity){
 if(!capacity)return;
 size_t k=0;
 while(*s && k+1<capacity){
  unsigned char a=(unsigned char)*s;
  if(a<128){out[k++]=(char)a;s++;continue;}
  unsigned int cp=0;int step=0;
  if((a&0xe0)==0xc0 && ((unsigned char)s[1]&0xc0)==0x80){cp=((a&31)<<6)|((unsigned char)s[1]&63);step=2;}
  else if((a&0xf0)==0xe0 && s[1] && s[2] && ((unsigned char)s[1]&0xc0)==0x80 && ((unsigned char)s[2]&0xc0)==0x80){cp=((a&15)<<12)|(((unsigned char)s[1]&63)<<6)|((unsigned char)s[2]&63);step=3;}
  if(!step){out[k++]='?';s++;continue;}
  unsigned char c='?';
  switch(cp){
   case 0x00c1:c=0xc1;break;case 0x00e1:c=0xe1;break;
   case 0x00c9:c=0xc9;break;case 0x00e9:c=0xe9;break;
   case 0x00cd:c=0xcd;break;case 0x00ed:c=0xed;break;
   case 0x00d3:c=0xd3;break;case 0x00f3:c=0xf3;break;
   case 0x00d6:c=0xd6;break;case 0x00f6:c=0xf6;break;
   case 0x0150:c=0xd5;break;case 0x0151:c=0xf5;break;
   case 0x00da:c=0xda;break;case 0x00fa:c=0xfa;break;
   case 0x00dc:c=0xdc;break;case 0x00fc:c=0xfc;break;
   case 0x0170:c=0xdb;break;case 0x0171:c=0xfb;break;
   case 0x2013:case 0x2014:case 0x2022:c='-';break;
  }
  out[k++]=(char)c;s+=step;
 }
 out[k]=0;
}

static int textwidth(XFontSet fs, const char* s){
 if(!s || !*s) return 0;
 if(fs)return Xutf8TextEscapement(fs,s,(int)strlen(s));
 if(fallback){char converted[4096];latin2text(s,converted,sizeof converted);return XTextWidth(fallback,converted,(int)strlen(converted));}
 return (int)strlen(s)*9;
}
static void textdraw(int x,int y,const char *str,unsigned int col, XFontSet fs){
 if(!str)return;
 color(col);
 if(fs){Xutf8DrawString(d,win,fs,gc,Px(x),Py(y),str,(int)strlen(str));}
 else if(fallback){char converted[4096];latin2text(str,converted,sizeof converted);XSetFont(d,gc,fallback->fid);XDrawString(d,win,gc,Px(x),Py(y),converted,(int)strlen(converted));}
}
// Native UTF-8 ellipsis; never split a multibyte Hungarian accented character.
static void textfit(int x,int y,const char* source,int maxwidth,unsigned int col,XFontSet fs){
 if(!source||maxwidth<=0)return;
 char work[PATH_MAX+512];snprintf(work,sizeof work,"%s",source);
 int pixels=Sx(maxwidth);
 if(textwidth(fs,work)<=pixels){textdraw(x,y,work,col,fs);return;}
 const char* mark="...";
 size_t n=strlen(work);
 while(n>0){
  do {n--;} while(n>0 && ((unsigned char)work[n]&0xc0)==0x80);
  work[n]=0;
  if(strlen(work)+strlen(mark)+1>=sizeof work) continue;
  char probe[sizeof work];snprintf(probe,sizeof probe,"%s%s",work,mark);
  if(textwidth(fs,probe)<=pixels){textdraw(x,y,probe,col,fs);return;}
 }
 textdraw(x,y,mark,col,fs);
}
// Preserve the important final directory for long Steam / removable-drive paths.
static void textpath(int x,int y,const char* source,int maxwidth,unsigned int col,XFontSet fs){
 if(!source||maxwidth<=0)return;
 if(textwidth(fs,source)<=Sx(maxwidth)){textdraw(x,y,source,col,fs);return;}
 const char *start=source;
 while(*start){
  const char* next=start+1;
  while((*next&0xc0)==0x80)next++;
  char buf[PATH_MAX+16];snprintf(buf,sizeof buf,"...%s",next);
  if(textwidth(fs,buf)<=Sx(maxwidth)){textdraw(x,y,buf,col,fs);return;}
  start=next;
 }
 textfit(x,y,source,maxwidth,col,fs);
}
// Split detail into readable, bounded lines instead of allowing overflow into artwork.
static void textwrap(int x,int y,const char* source,int maxwidth,int maxlines,int lineheight,unsigned int col,XFontSet fs){
 if(!source||!maxlines)return;
 char buf[2400];snprintf(buf,sizeof buf,"%s",source);
 char* rest=buf;
 for(int row=0;row<maxlines && *rest;row++){
  while(*rest==' ')rest++;
  if(!*rest)break;
  if(row==maxlines-1){textfit(x,y+row*lineheight,rest,maxwidth,col,fs);break;}
  size_t n=strlen(rest), lastspace=0,limit=0;
  for(size_t i=0;i<n;){
   if(rest[i]==' ')lastspace=i;
   size_t next=i+1;
   while(next<n && ((unsigned char)rest[next]&0xc0)==0x80)next++;
   char saved=rest[next];rest[next]=0;
   int fits=textwidth(fs,rest)<=Sx(maxwidth);
   rest[next]=saved;
   if(!fits)break;
   limit=next;
   i=next;
  }
  if(!limit){textfit(x,y+row*lineheight,rest,maxwidth,col,fs);break;}
  size_t split=(limit<n && lastspace>0 && lastspace<=limit)?lastspace:limit;
  char saved=rest[split];rest[split]=0;
  textdraw(x,y+row*lineheight,rest,col,fs);
  rest[split]=saved;
  rest+=split;
 }
}
static XFontSet loadfont(int size, int bold) {
 // Prefer Helvetica Latin-2 for crisp, sans-serif Hungarian glyphs.
 // Xfontset supports multi-font fallback on Bazzite/CachyOS XWayland.
 const char *weight=bold?"bold":"medium";
 char pattern[220];char** missing=NULL;int n=0;char* def=NULL;
 const char* families[]={"helvetica","lucida","fixed",NULL};
 for(int i=0;families[i];i++){
  snprintf(pattern,sizeof pattern,"-*-%s-%s-r-normal--%d-*-*-*-*-*-iso8859-2",families[i],weight,size);
  XFontSet f=XCreateFontSet(d,pattern,&missing,&n,&def);
  if(missing){XFreeStringList(missing);missing=NULL;}
  if(f)return f;
 }
 XFontSet f=XCreateFontSet(d,"-*-*-*-r-normal--*-*-*-*-*-*-iso8859-2",&missing,&n,&def);
 if(missing)XFreeStringList(missing);
 return f;
}
static int fit_font_size(int nominal){int n=Sx(nominal);return n<10?10:(n>nominal+8?nominal+8:n);}
static void resize_fonts(void){
 if(font_scale_width==canvasw && f_title)return;font_scale_width=canvasw;
 XFontSet *slots[]={&f_title,&f_body,&f_small,&f_condensed,&f_hero};int size[]={19,18,16,17,34};int bold[]={1,0,0,1,1};
 for(int i=0;i<5;i++){XFontSet next=loadfont(fit_font_size(size[i]),bold[i]);if(next){if(*slots[i])XFreeFontSet(d,*slots[i]);*slots[i]=next;}}
}
static void freeimg(Image* im){free(im->pixels);im->pixels=NULL;im->w=im->h=0;}
static int readpng(const char* filename,Image* im){
 png_image pi;memset(&pi,0,sizeof pi);pi.version=PNG_IMAGE_VERSION;
 if(!png_image_begin_read_from_file(&pi,filename))return 0;
 if(pi.width>4096||pi.height>4096||pi.width==0||pi.height==0){png_image_free(&pi);return 0;}
 pi.format=PNG_FORMAT_RGB;
 size_t count=(size_t)pi.width*pi.height;
 unsigned char* tmp=malloc(count*3);if(!tmp){png_image_free(&pi);return 0;}
 if(!png_image_finish_read(&pi,NULL,tmp,0,NULL)){free(tmp);png_image_free(&pi);return 0;}
 uint32_t* pixels=malloc(count*sizeof(uint32_t));if(!pixels){free(tmp);png_image_free(&pi);return 0;}
 for(size_t i=0;i<count;i++){pixels[i]=rgb((tmp[i*3]<<16)|(tmp[i*3+1]<<8)|tmp[i*3+2]);}
 free(tmp);freeimg(im);im->pixels=pixels;im->w=(int)pi.width;im->h=(int)pi.height;
 png_image_free(&pi);return 1;
}
static void blit(Image* im,int x,int y,int w,int h){
 if(!im->pixels||w<=0||h<=0)return;
 // Resample pre-built image with nearest sampling; backgrounds are mostly static.
 int realw=Sx(w),realh=Sy(h),xx=Px(x),yy=Py(y);
 if(realw<=0||realh<=0)return;
 uint32_t* buf=malloc((size_t)realw*realh*4);if(!buf)return;
 for(int row=0;row<realh;row++){
  int sy=(int)((int64_t)row*im->h/realh);
  for(int col=0;col<realw;col++){
   int sx=(int)((int64_t)col*im->w/realw);
   buf[(size_t)row*realw+col]=im->pixels[(size_t)sy*im->w+sx];
  }
 }
 XImage* xi=XCreateImage(d,visual,(unsigned int)depth,ZPixmap,0,(char*)buf,(unsigned int)realw,(unsigned int)realh,32,0);
 if(xi){XPutImage(d,win,gc,xi,0,0,xx,yy,(unsigned int)realw,(unsigned int)realh);XDestroyImage(xi);}else free(buf);
}
static void cleanline(char* s){for(size_t i=0;s[i];i++)if(s[i]=='\n'||s[i]=='\r'||s[i]=='\t')s[i]=' ';}
static void statefile(char* target,size_t size){snprintf(target,size,"%s/paths.tsv",state);}
static void savepaths(){char file[PATH_MAX];statefile(file,sizeof file);FILE* f=fopen(file,"w");if(!f)return;for(int i=0;i<game_count;i++)if(*paths[i])fprintf(f,"%s\t%s\n",games[i].id,paths[i]);fclose(f);}
static void loadpaths(){char file[PATH_MAX];statefile(file,sizeof file);FILE* f=fopen(file,"r");if(!f)return;char line[PATH_MAX+80];while(fgets(line,sizeof line,f)){char *tab=strchr(line,'\t');if(!tab)continue;*tab++=0;char* nl=strchr(tab,'\n');if(nl)*nl=0;for(int i=0;i<game_count;i++)if(!strcmp(line,games[i].id))snprintf(paths[i],sizeof paths[i],"%s",tab);}fclose(f);}
static void status(const char* a,const char* b){snprintf(status_line,sizeof status_line,"%s",a);snprintf(detail_line,sizeof detail_line,"%s",b);cleanline(status_line);cleanline(detail_line);}
typedef struct{int idx;unsigned int accent;const char *theme,*note;} VisualCard;
static const VisualCard visual_cards[]={
 {10,0x68bfff,"ŰRREPÜLÉS • FELFEDEZÉS","V1.2 • ÖRÖKÖLT"},
 {12,0xffbc62,"LAKÓAUTÓ • UTAZÁS • TÚLÉLÉS","V3 • 1307 magyar sor"},
 {14,0xffa64c,"JÁRMŰVEK • PÁLYÁK • SZIMULÁCIÓ","R99 • 30 343 magyar rekord (részleges)"}
};
static const VisualCard *visual_card(int i){if(planet_mode)return NULL;for(size_t n=0;n<sizeof visual_cards/sizeof visual_cards[0];n++)if(visual_cards[n].idx==i)return &visual_cards[n];return NULL;}
static void load_selected(){if(bg_index==selected)return;char p[PATH_MAX];freeimg(&bg);freeimg(&hero);snprintf(p,sizeof p,"%s/assets/%s.png",root,games[selected].id);readpng(p,&bg);if(visual_card(selected)){snprintf(p,sizeof p,"%s/assets/visual_%s.png",root,games[selected].id);readpng(p,&hero);}bg_index=selected;}
static int preview_open=0;
// Fit the complete image into the same frame at any window aspect ratio.
static void fit_image(Image *im,int x,int y,int w,int h){
 if(!im->pixels||im->w<=0||im->h<=0)return;
 int rw=Sx(w),rh=Sy(h);
 if(rw<=0||rh<=0)return;
 if((long long)rw*im->h>(long long)rh*im->w){
  int fitw=(int)((long long)rh*im->w*W/(im->h*(long long)canvasw));
  x+=(w-fitw)/2;w=fitw;
 }else{
  int fith=(int)((long long)rw*im->h*H/(im->w*(long long)canvash));
  y+=(h-fith)/2;h=fith;
 }
 blit(im,x,y,w,h);
}
static void render_visual_card(const VisualCard *v){
 // The old baked game art is fully covered ONLY on the three requested profiles.
 // Official/user-approved screenshot stays aspect-preserved in a dedicated frame.
 rectscale(325,110,1197,469,0x071624,0x2a7088);frameaccent(325,110,1197,469,v->accent);
 rectscale(345,134,442,395,0x091b29,0x214459);
 box(Px(345),Py(134),Sx(5),Sy(395),v->accent);
 textfit(367,173,"GAMESTECH PROFESSIONAL HU",405,0x9de8f6,f_small);
 textfit(367,230,games[selected].name,407,0xf5fbff,f_hero?f_hero:f_title);
 textfit(367,264,"MAGYAR FORDÍTÁS TELEPÍTŐ",405,v->accent,f_title);
 rectscale(367,287,389,39,0x07131e,v->accent);textfit(379,312,v->note,365,0xffffff,f_small);
 textfit(367,361,v->theme,403,0xffffff,f_small);
 linescale(367,385,755,385,0x29617a);
 textfit(367,421,selected==10?"Windows CP1250 / UTF-8":"Windows / Linux",405,0xc3e8f2,f_title);
 textfit(367,450,selected==10?"Linux: meglévő Proton / Wine":"Ellenőrizhető telepítés és visszaállítás",405,0x9ec9da,f_small);
 textfit(367,495,selected==10?"BEÁGYAZOTT PYTHON 3.11 • KIVÉTEL":"KÖZÖSSÉGI FORDÍTÁS",405,v->accent,f_small);
 rectscale(802,134,697,396,0x04101a,0x28586e);fit_image(&hero,808,140,685,384);frameaccent(802,134,697,396,v->accent);
 if(!hero.pixels)textfit(875,340,"Játékkép nem érhető el",580,0xaec6d4,f_title);
 textfit(808,555,"JÁTÉK IHLETTE ILLUSZTRÁCIÓ • ELŐNÉZET",685,0x8cdfeb,f_small);
 rectscale(740,766,770,140,0x071624,0x2a7088);frameaccent(740,766,770,140,v->accent);
 box(Px(757),Py(790),Sx(5),Sy(82),v->accent);textfit(775,817,games[selected].name,455,0xffffff,f_title);textfit(775,850,v->theme,455,v->accent,f_small);
 fit_image(&hero,1266,774,237,124);
}
static void render(){
 load_selected();
 // Expose only the non-sensitive status and selected profile for accessibility/native verification.
 Atom utf8=XInternAtom(d,"UTF8_STRING",False);
 XChangeProperty(d,win,XInternAtom(d,"GAMESTECH_UI_STATUS",False),utf8,8,PropModeReplace,(const unsigned char*)status_line,(int)strlen(status_line));
 XChangeProperty(d,win,XInternAtom(d,"GAMESTECH_SELECTED_PROFILE",False),utf8,8,PropModeReplace,(const unsigned char*)games[selected].id,(int)strlen(games[selected].id));
 const char *art=hero.pixels?"game-specific":"baseline";
 XChangeProperty(d,win,XInternAtom(d,"GAMESTECH_HERO_KIND",False),utf8,8,PropModeReplace,(const unsigned char*)art,(int)strlen(art));box(0,0,winw,winh,0x020a12);
 if(preview_open){
  rectscale(45,28,1446,966,0x061726,0x328db5);
  textfit(72,73,games[selected].name,1120,0xffffff,f_title);
  rectscale(1231,42,235,49,0x173b53,0x50c5ec);
  textfit(1255,75,"BEZÁRÁS (ESC)",190,0xffffff,f_small);
  box(Px(68),Py(105),Sx(1400),Sy(840),0x020a12);
  if(visual_card(selected)&&hero.pixels)fit_image(&hero,68,105,1400,840);else fit_image(&bg,68,105,1400,840);
  XFlush(d);return;
 }
 blit(&bg,0,0,W,H);
 if(planet_mode){rectscale(325,110,1197,469,0x071624,0x2a7088);textfit(370,220,"THE PLANET CRAFTER",1050,0xf5fbff,f_hero);textfit(370,300,"MAGYAR FORDÍTÁS  •  STEAM V2.210",1050,0x9de8f6,f_title);textfit(370,390,"Natív, ellenőrzött Unity TextAsset telepítés",1050,0xffffff,f_body);}
 const VisualCard *v=visual_card(selected);if(v&&hero.pixels)render_visual_card(v);
 if(selected==3)frameaccent(325,110,1197,469,0x37b9e8);
 // High-contrast, legible title/version layer; keep original artwork unmodified.
 const int top=112,step=68,visible=10;
 for(int j=0;j<visible;j++){
  int i=scrolloff+j;if(i>=game_count)break;
  int y=top+j*step,sel=(i==selected);
  rectscale(14,y,310,62,sel?0x292316:0x061c2e,sel?0xffc44e:0x378db6);
  rectscale(19,y+3,96,56,0x020a12,sel?0xffc44e:0x378db6);
  fit_image(&thumbs[i],20,y+4,94,54);
  // Consistent opaque text region over the artwork; no faint labels.
  box(Px(117),Py(y+3),Sx(203),Sy(55),sel?0x292316:0x061c2e);
  XFontSet title_font=(i==13?f_small:f_title);
  if(textwidth(title_font,games[i].name)>Sx(195))title_font=f_condensed;
  textfit(120,y+26,games[i].name,198,0xffffff,title_font);
  textfit(120,y+48,games[i].ver,195,sel?0xffffff:0x9df1ff,f_small);
  if(*paths[i])rectscale(315,y+8,6,6,0x56f1b2,0x56f1b2);
 }
 // Replace outdated text baked into the source artwork for these two updated games.
 // Only overlay known old-version badge positions; do not modify any art files.
 if(!planet_mode&&selected==0){
  rectscale(418,321,282,37,0x03182b,0x16b8ee);
  textfit(430,347,"1.6.05.1 / 1.6.05.0",250,0xffffff,f_small);
  rectscale(410,365,560,94,0x081824,0x16b8ee);
  textfit(421,398,"Blood and Ice – előzetes magyarítás",411,0xffffff,f_small);
  textfit(421,422,"46 972 magyarított/eltérő rekord",411,0xffffff,f_small);
  textfit(421,445,"8 543 változatlan; részleges fordítás",411,0xffd479,f_small);
  rectscale(402,525,190,24,0x081824,0x081824);
  textfit(408,543,"Előzetes",100,0xffffff,f_small);
 }else if(selected==3){
  int badgeY=292;
  rectscale(418,badgeY,282,37,0x03182b,0x16b8ee);
  textfit(430,badgeY+26,selected==3?"TAR TREK – ELŐZETES":"V1.0 – ELŐZETES",250,0xffffff,f_small);
  rectscale(410,365,560,94,0x081824,0x16b8ee);
  textfit(421,398,selected==3?"6 627 feldolgozott rekord":"6 399 / 30 810 magyar rekord",411,0xffffff,f_small);
  textfit(421,422,selected==3?"IoStore tesztkiadás":"Frissítés után újrailleszthető",411,0xffffff,f_small);
  textfit(421,445,"Játékpróba szükséges",411,0xffd479,f_small);
  rectscale(402,525,190,24,0x081824,0x081824);
  textfit(408,543,"Előzetes",155,0xffffff,f_small);
 }else if(selected==5){
  rectscale(418,322,269,57,0x15120b,0xf0aa22);
  textfit(429,358,"V5.4 AUTO-REPAIR",237,0xffffff,f_small);
 }
 int fy=top+visible*step;
 rectscale(14,fy,310,60,0x061726,0x328db5);
 textfit(29,fy+27,"További játékok",273,0xffffff,f_title);
 textfit(29,fy+50,"Egérkerék: lista  |  Kép: előnézet",271,0xa8f3ff,f_small);
 // Strong path field contrast; display the game folder rather than cutting it off mid-name.
 rectscale(338,620,772,44,0x010b15,0x13b7ef);
 const char* path=*paths[selected]?paths[selected]:"Nincs kiválasztva – AUTOMATIKUS FELISMERÉS vagy TALLÓZÁS";
 textpath(352,649,path,740,*paths[selected]?0x9affdc:0xffdf8a,f_body);
 // Native controls match the operation hitboxes, including the dedicated update entry.
 rectscale(1117,620,219,44,0x041e32,0x27c4f5);textfit(1128,649,"AUTOMATIKUS FELISMERÉS",197,0xffffff,f_small);
 rectscale(1345,620,163,44,0x041e32,0x27c4f5);textfit(1362,649,"TALLÓZÁS",130,0xffffff,f_small);
 rectscale(1045,56,145,42,0x041e32,0x27c4f5);textfit(1061,83,"FRISSÍTÉS",113,0xffffff,f_small);
 // High-contrast native action labels remain readable even on complex art.
 const struct {int x,w;const char* label;int main;} buttons[]={
  {335,271,"TELEPÍTÉS",1}, {616,252,"ELLENŐRZÉS",0},
  {880,346,"VISSZAÁLLÍTÁS / ELTÁVOLÍTÁS",0}, {1238,265,"KILÉPÉS",0}
 };
 for(int i=0;i<4;i++){
  int xx=buttons[i].x,ww=buttons[i].w;
  rectscale(xx,680,ww,67,buttons[i].main?0x543200:0x041e32,buttons[i].main?0xffd052:0x27c4f5);
  int wwtext=textwidth(f_title,buttons[i].label);
  int mid=xx+ww/2;
  int tx=mid-(wwtext*W/canvasw)/2;
  textfit(tx,720,buttons[i].label,ww-25,buttons[i].main?0xffeb9a:0xf4fbff,f_title);
 }
 // Installer status has its own high-contrast title. The source artwork stays unchanged.
 rectscale(340,766,238,29,0x021522,0x20b8e6);
 textfit(351,788,"TELEPÍTŐ ÁLLAPOTA",213,0xe5faff,f_small);
 rectscale(593,766,124,29,0x05334a,0x41cfff);
 textfit(608,788,"NAPLÓ",97,0xffffff,f_small);
 // Both lines stay inside the dedicated panel, never over the original artwork.
 rectscale(330,798,390,106,0x010e1b,0x288fbb);
 textwrap(345,824,status_line,357,2,21,busy?0xffd479:0xffffff,f_small);
 textwrap(345,869,detail_line,357,2,21,0xe7f7ff,f_small);
 XFlush(d);
}
static int inside(int x,int y,int l,int t,int r,int b){return x>=l&&x<=r&&y>=t&&y<=b;}
// R15.3: an explicit browse/installer action may receive the Steam common folder.
// Resolve it without shell interpolation, saving only a verified game root.
static void newchild_path(const char* action,const char* path){
 if(busy)return;
 if(!strcmp(action,"install")&&selected==11){status("AION 2: telepítés zárolva.","A korábbi DAT-fájl hibás volt.");render();return;}
 if(strcmp(action,"detect")!=0&&(!path||!*path)){status("Előbb válassz játékmappát.","AUTOMATIKUS FELISMERÉS vagy TALLÓZÁS");render();return;}
 child=fork();if(child<0){status("Folyamatindítás sikertelen.",strerror(errno));render();return;}
 if(child==0){
  FILE* f=fopen(logpath,"w");if(f){dup2(fileno(f),STDOUT_FILENO);dup2(fileno(f),STDERR_FILENO);fclose(f);}
  char script[PATH_MAX];snprintf(script,sizeof script,"%s/dispatch_linux.sh",root);
  if(!strcmp(action,"update")){char exe[PATH_MAX],pid[32];snprintf(exe,sizeof exe,"%s/gamestech-hu-native",root);snprintf(pid,sizeof pid,"%ld",(long)getppid());execl(exe,exe,"update","--root",root,"--platform","linux","--parent-pid",pid,(char*)NULL);}
  else if(planet_mode){char exe[PATH_MAX],component[PATH_MAX];snprintf(exe,sizeof exe,"%s/gamestech-hu-native",root);snprintf(component,sizeof component,"%s/KULON_TELEPITO/PlanetCrafter",root);if(!strcmp(action,"detect"))execl(exe,exe,"planet-detect",(char*)NULL);else if(!strcmp(action,"resolve"))execl(exe,exe,"planet-resolve","--path",path,(char*)NULL);else execl(exe,exe,"planet",action,"--game",path,"--component",component,(char*)NULL);}
  else if(!strcmp(action,"detect")) execl("/usr/bin/bash","bash",script,"--detect",games[selected].id,(char*)NULL);
  else if(!strcmp(action,"resolve")) execl("/usr/bin/bash","bash",script,"--resolve",games[selected].id,path,(char*)NULL);
  else execl("/usr/bin/bash","bash",script,action,games[selected].id,path,(char*)NULL);
  _exit(127);
 }
 snprintf(child_action,sizeof child_action,"%s",action);busy=1;mode=!strcmp(action,"update")?3:(!strcmp(action,"detect")||!strcmp(action,"resolve"))?1:2;
 status(mode==1?"Játékmappa keresése (max. 30 mp)...":"Művelet folyamatban...","A HUB válaszképes marad. A háttérkeresés automatikusan soha nem indul.");render();
}
static void newchild(const char* action){newchild_path(action,paths[selected]);}
static void finishchild(){
 if(!busy||child<=0)return;
 int statuscode=0;
 pid_t res=waitpid(child,&statuscode,WNOHANG);
 if(res<=0)return;
 int ok=WIFEXITED(statuscode)&&WEXITSTATUS(statuscode)==0;
 FILE* f=fopen(logpath,"r");char line[PATH_MAX+256],last[PATH_MAX]="",issue[1024]="";
 if(f){
  while(fgets(line,sizeof line,f)){
   size_t n=strlen(line);while(n&&(line[n-1]=='\r'||line[n-1]=='\n'))line[--n]=0;
   if(!n)continue;
   snprintf(last,sizeof last,"%s",line);
   if((strstr(line,"[HIBA]")||strstr(line,"HIBA:")||strstr(line,"RuntimeError:")||strstr(line,"Error:"))&&!issue[0])
    snprintf(issue,sizeof issue,"%s",line);
  }
  fclose(f);
 }
 busy=0;child=0;
 if(mode==3){if(ok&&!strcmp(last,"GAMESTECH_UPDATE_HANDOFF_READY")){shutdown_requested=1;status("Frissítés átadva.","A natív segéd ellenőrzi az új grafikus alkalmazást.");}else status(ok?"Frissítés ellenőrizve.":"Frissítési hiba.",(*issue?issue:last));render();return;}
 if(mode==1){
  // detect command prints exactly one game path on stdout when found.
  if(ok&&*last&&last[0]=='/') {snprintf(paths[selected],PATH_MAX,"%.4000s",last);savepaths();status("Játék megtalálva.",last);}
  else if(WIFEXITED(statuscode)&&WEXITSTATUS(statuscode)==124) status("A keresés időkorlátja lejárt.","Válaszd ki közvetlenül a játék mappáját.");
  else status("Nincs egyértelmű játékmappa.","Használd a TALLÓZÁS gombot.");
 }else if(ok && !strcmp(child_action,"install")){
  status("Fordítás telepítve", ""); // backend exit 0 only after target verification
 }else if(!ok && WIFSIGNALED(statuscode)){
  status("Művelet megszakítva.","A részletes napló a NAPLÓ gombbal érhető el.");
 }else if(ok && !strcmp(games[selected].id,"dune")){
  status("Dune: művelet befejeződött.",(*last?last:"Előzetes magyarítás; játékpróba szükséges."));
 }else if(ok && !strcmp(games[selected].id,"mainseq")){
  status("Művelet lefutott – játékbeli próba szükséges.",
    "Az Unreal fordítás betöltése még nem bizonyított. Játékpróba: Új játék / Beállítások.");
 }else{status(ok?"Művelet sikeresen befejeződött.":"Hiba a művelet során. Nyisd meg a NAPLÓT!",(!ok&&*issue)?issue:(*last?last:"Részletes jelentés: ~/.local/state/gamestech-hub-r1420/latest.log"));}
 render();
}
static void browse(){
 if(busy)return;
 char cmd[PATH_MAX];snprintf(cmd,sizeof cmd,"if command -v kdialog >/dev/null 2>&1; then kdialog --getexistingdirectory; elif command -v zenity >/dev/null 2>&1; then zenity --file-selection --directory; else exit 1; fi");
 FILE* f=popen(cmd,"r");if(!f){status("Tallózás nem indult.","KDE kdialog vagy Zenity szükséges.");render();return;}
 char p[PATH_MAX]={0};if(fgets(p,sizeof p,f)){size_t n=strlen(p);while(n&&(p[n-1]=='\r'||p[n-1]=='\n'))p[--n]=0;}
 int rc=pclose(f); if(rc==0&&*p){
  newchild_path("resolve",p);
 }
 render();
}
static void eventclick(int x,int y,int button){
 if(x<offsetx||y<offsety||x>=offsetx+canvasw||y>=offsety+canvash)return;
 x=(x-offsetx)*W/canvasw;y=(y-offsety)*H/canvash;
 if(preview_open){
  if(button==Button1 && inside(x,y,1231,42,1466,91)){preview_open=0;render();}
  return;
 }
 if(button==4||button==5){if(inside(x,y,0,80,315,900)){scrolloff+=(button==4?-1:1);if(scrolloff<0)scrolloff=0;if(scrolloff>(game_count>10?game_count-10:0))scrolloff=(game_count>10?game_count-10:0);render();}return;}
 if(button!=1)return;
 if(inside(x,y,593,764,721,797)){
  if(access(logpath,R_OK)==0){
   pid_t viewer=fork();
   if(viewer==0){execlp("xdg-open","xdg-open",logpath,(char*)NULL);_exit(127);}
  }else{status("Még nincs telepítési napló.","Futtass egy telepítést vagy ellenőrzést.");render();}
  return;
 }
 if(busy)return;
 if(inside(x,y,14,112,324,792)){
  int offset=(y-112)/68,ind=scrolloff+offset;
  if(ind>=0&&ind<game_count&&((y-112)%68)<62){selected=ind;preview_open=inside(x,y,19,112+68*offset+3,115,112+68*offset+59);status("Készen áll.","Az automatikus felismerés csak külön kattintásra indul.");render();return;}
 }
 if(inside(x,y,14,792,324,852)){scrolloff=(scrolloff==(game_count>10?game_count-10:0)?0:(game_count>10?game_count-10:0));render();return;}
 if(inside(x,y,1045,56,1190,98)){newchild_path("update",root);return;}
 if(inside(x,y,1117,620,1336,664)){newchild("detect");return;}
 if(inside(x,y,1345,620,1508,664)||inside(x,y,338,620,1110,664)){browse();return;}
 if(inside(x,y,335,680,607,747)){newchild("install");return;}
 if(inside(x,y,616,680,868,747)){newchild("diagnostics");return;}
 if(inside(x,y,880,680,1226,747)){newchild("restore");return;}
 if(inside(x,y,1238,680,1503,747)){XDestroyWindow(d,win);exit(0);}
}
static void findroot(const char* argv0){
 if(strchr(argv0,'/')){char temp[PATH_MAX];if(realpath(argv0,temp)){char* s=strrchr(temp,'/');if(s)*s=0;snprintf(root,sizeof root,"%s",temp);return;}}
 if(!getcwd(root,sizeof root)){fprintf(stderr,"Cannot determine HUB directory\n");exit(1);}
}
static void ensure_state_dir(const char* dst){
 char tmp[PATH_MAX];snprintf(tmp,sizeof tmp,"%s",dst);
 for(char* q=tmp+1;*q;q++)if(*q=='/'){
  *q=0;if(mkdir(tmp,0700) && errno!=EEXIST){perror(tmp);exit(1);}*q='/';
 }
 if(mkdir(tmp,0700) && errno!=EEXIST){perror(tmp);exit(1);}
}
static void update_progress(void){
 if(!busy||mode!=3)return;
 FILE* f=fopen(logpath,"r");if(!f)return;
 if(fseek(f,0,SEEK_END)){fclose(f);return;}long end=ftell(f);
 if(end<0){fclose(f);return;}if(end>4096)fseek(f,end-4096,SEEK_SET);else rewind(f);
 char line[2048],last[2000]="";while(fgets(line,sizeof line,f)){size_t n=strlen(line);while(n&&(line[n-1]=='\r'||line[n-1]=='\n'))line[--n]=0;if(n)snprintf(last,sizeof last,"%.1999s",line);}fclose(f);
 if(*last&&strcmp(last,detail_line)){status("Frissítés folyamatban...",last);render();}
}
static void gui_health(void){
 if(health_sent||!painted)return;
 const char* path=getenv("GAMESTECH_UPDATE_HEALTH_PATH");const char* token=getenv("GAMESTECH_UPDATE_HEALTH_TOKEN");
 if(!path||!token||strlen(token)!=64||strlen(path)>PATH_MAX-64)return;
 for(const char* x=token;*x;x++)if(!((*x>='0'&&*x<='9')||(*x>='a'&&*x<='f')))return;
 const char* base=strrchr(path,'/');base=base?base+1:path;if(strcmp(base,"new-gui.health")&&strcmp(base,"health"))return;
 XWindowAttributes attr;if(!XGetWindowAttributes(d,win,&attr)||attr.map_state!=IsViewable)return;XSync(d,False);
 if(access(path,F_OK)==0)return;
 char temp[PATH_MAX];snprintf(temp,sizeof temp,"%s.tmp-XXXXXX",path);int fd=mkstemp(temp);if(fd<0)return;FILE* f=fdopen(fd,"w");if(!f){close(fd);unlink(temp);return;}
 int ok=fprintf(f,"%s\n%ld\n",token,(long)getpid())>0&&fflush(f)==0&&fsync(fd)==0;int closed=fclose(f);if(ok&&closed==0&&rename(temp,path)==0)health_sent=1;else unlink(temp);
}
int main(int argc,char** argv){
 if(!setlocale(LC_ALL,""))setlocale(LC_ALL,"C.UTF-8");
 const char* current=setlocale(LC_CTYPE,NULL);
 if(!current || (!strstr(current,"UTF-8") && !strstr(current,"utf8")))setlocale(LC_ALL,"C.UTF-8");
 findroot(argv[0]);
 if(argc>=2&&!strcmp(argv[1],"--planet")){planet_mode=1;game_count=1;games[0]=(Game){"planet","The Planet Crafter","Steam v2.210 • V1.2","1284190","Planet Crafter_Data/resources.assets"};}
 const char* home=getenv("HOME");if(!home)home="/tmp";
 snprintf(state,sizeof state,"%s/.local/state/gamestech-hub-r1420%s",home,planet_mode?"/planet":"");
 ensure_state_dir(state);
 snprintf(logpath,sizeof logpath,"%s/latest.log",state);
 loadpaths();
 if(argc>=3 && !strcmp(argv[1],"--select")){
  for(int i=0;i<game_count;i++)if(!strcmp(argv[2],games[i].id)){
   selected=i;scrolloff=(i>=10?(game_count>10?game_count-10:0):0);break;
  }
 }
 d=XOpenDisplay(NULL);if(!d){fprintf(stderr,"No X11 / XWayland display available\n");return 2;}
 int screen=DefaultScreen(d);visual=DefaultVisual(d,screen);depth=DefaultDepth(d,screen);
 int screenw=DisplayWidth(d,screen),screenh=DisplayHeight(d,screen);
 winw=screenw>=1600?1536:(screenw>=1100?screenw-55:screenw-20);
 winh=screenh>=1100?1024:(screenh>=760?screenh-65:screenh-40);
 if(winw<920)winw=920;
 if(winh<625)winh=625;
 win=XCreateSimpleWindow(d,RootWindow(d,screen),0,0,(unsigned int)winw,(unsigned int)winh,0,BlackPixel(d,screen),BlackPixel(d,screen));
 XStoreName(d,win,planet_mode?"GamesTech – The Planet Crafter " GT_RELEASE_LABEL:"GamesTech HU Professional - " GT_RELEASE_LABEL);
 Xutf8SetWMProperties(d,win,planet_mode?"GamesTech – The Planet Crafter " GT_RELEASE_LABEL:"GamesTech HU Professional - " GT_RELEASE_LABEL, "GamesTech HU", NULL,0,NULL,NULL,NULL);
 XSizeHints hint;memset(&hint,0,sizeof hint);hint.flags=PMinSize;hint.min_width=920;hint.min_height=625;XSetWMNormalHints(d,win,&hint);
 Atom wm_delete=XInternAtom(d,"WM_DELETE_WINDOW",False);
 XSetWMProtocols(d,win,&wm_delete,1);
 XSelectInput(d,win,ExposureMask|ButtonPressMask|StructureNotifyMask|KeyPressMask);
 gc=XCreateGC(d,win,0,NULL);
 fallback=XLoadQueryFont(d,"-*-helvetica-medium-r-normal--17-*-*-*-*-*-iso8859-2");
 if(!fallback)fallback=XLoadQueryFont(d,"fixed");
 update_canvas();resize_fonts();
 for(int i=0;i<game_count;i++){char p[PATH_MAX];snprintf(p,sizeof p,"%s/assets/thumb_%s.png",root,games[i].id);readpng(p,&thumbs[i]);}
 XMapWindow(d,win);render();const char* notice=getenv("GAMESTECH_UPDATE_NOTICE");if(notice&&*notice){status(notice,"");render();}
 int running=1;if(argc==2&&!strcmp(argv[1],"--open-update"))newchild_path("update",root);
 while(running&&!shutdown_requested){
  while(XPending(d)){
   XEvent e;XNextEvent(d,&e);
   if(e.type==Expose && e.xexpose.count==0){render();painted=1;}
   else if(e.type==ConfigureNotify){if(winw!=e.xconfigure.width||winh!=e.xconfigure.height){winw=e.xconfigure.width;winh=e.xconfigure.height;update_canvas();resize_fonts();render();}}
   else if(e.type==ButtonPress)eventclick(e.xbutton.x,e.xbutton.y,e.xbutton.button);
   else if(e.type==KeyPress){KeySym key=XLookupKeysym(&e.xkey,0);if(preview_open){if(key==XK_Escape||key==XK_Return){preview_open=0;render();}}else if(key==XK_Escape){if(!busy||mode==1)running=0;else{status("Telepítés folyamatban.","A biztonságos befejezésig az ablak nyitva marad.");render();}}else if((key==XK_p||key==XK_P)&&!busy){preview_open=1;render();}else if(key==XK_Return && !busy){newchild("detect");}else if(key==XK_Up){if(scrolloff>0)scrolloff--;render();}else if(key==XK_Down){if(scrolloff<(game_count>10?game_count-10:0))scrolloff++;render();}}
   else if(e.type==ClientMessage && (Atom)e.xclient.data.l[0]==wm_delete){if(!busy||mode==1)running=0;else{status("Telepítés folyamatban.","A biztonságos befejezésig az ablak nyitva marad.");render();}}
   else if(e.type==DestroyNotify)running=0;
  }
  finishchild();update_progress();gui_health();
  struct timespec pause={0,120000000};nanosleep(&pause,NULL);
 }
 if(busy&&child>0)kill(child,SIGTERM);
 freeimg(&bg);freeimg(&hero);for(int i=0;i<game_count;i++)freeimg(&thumbs[i]);
 XFreeGC(d,gc);XDestroyWindow(d,win);XCloseDisplay(d);return 0;
}
