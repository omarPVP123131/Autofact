/* Preparation harness only, NOT shipped to the user. Win32 API bridge equivalent to PS pilot. */
#include <windows.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static DWORD wanted; static HWND target;
static BOOL CALLBACK find_window(HWND h, LPARAM p) {
 DWORD pid=0; char title[128]; GetWindowThreadProcessId(h,&pid);
 if(pid==wanted && IsWindowVisible(h) && GetWindowTextA(h,title,128)>0 && strncmp(title,"Autofact",8)==0){target=h;return FALSE;} return TRUE;
}
int main(int argc,char**argv) {
 if(argc<3)return 2; wanted=(DWORD)strtoul(argv[1],0,10);EnumWindows(find_window,0);if(!target)return 3;
 char* op=argv[2];
 if(!strcmp(op,"rect")){RECT r;POINT p={0,0};if(!GetClientRect(target,&r)||!ClientToScreen(target,&p))return 4;printf("%ld %ld %ld %ld\n",p.x,p.y,r.right,r.bottom);return 0;}
 if(!strcmp(op,"focus")){SetForegroundWindow(target);Sleep(100);return GetForegroundWindow()==target?0:5;}
 if(!strcmp(op,"close"))return PostMessageW(target,WM_CLOSE,0,0)?0:6;
 if(!strcmp(op,"move")){POINT p={atoi(argv[3]),atoi(argv[4])};if(!ClientToScreen(target,&p))return 7;return SetCursorPos(p.x,p.y)?0:8;}
 if(!strcmp(op,"down")){mouse_event(MOUSEEVENTF_LEFTDOWN,0,0,0,0);return 0;}
 if(!strcmp(op,"up")){mouse_event(MOUSEEVENTF_LEFTUP,0,0,0,0);return 0;}
 if(!strcmp(op,"keydown")||!strcmp(op,"keyup")){int vk=atoi(argv[3]);int scan=vk==32?0x39:vk==76?0x26:0;if(!scan)return 9;DWORD lp=1u|((DWORD)scan<<16);BOOL up=!strcmp(op,"keyup");if(up)lp|=0xc0000000u;return PostMessageW(target,up?WM_KEYUP:WM_KEYDOWN,vk,(LPARAM)lp)?0:10;}
 return 11;
}
