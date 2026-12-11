// Lançador de PurplePen.app (macOS): o executável da aplicação (CFBundleExecutable).
//
// O Finder entrega os ficheiros abertos com duplo clique por um evento da aplicação (Apple Event "odoc"), não pela
// linha de comandos; o programa (purple-pen, em Rust) só lê a linha de comandos. Este lançador recebe esses eventos e
// arranca o purple-pen, ao lado dele em Contents/MacOS, com o ficheiro como argumento: uma janela do programa por
// ficheiro, como em Windows.
//
// - Aberto com ficheiros (duplo clique, "open ficheiro.ppen"): um purple-pen por ficheiro.
// - Aberto sem ficheiros (ícone da aplicação, "open --args ..."): um purple-pen com os argumentos recebidos.
// - Enquanto houver um purple-pen aberto, o lançador continua a correr, sem ícone na Dock, para receber os ficheiros
//   abertos depois (o macOS entrega-os à aplicação que já corre); termina quando o último fecha.
//
// Compilado pelo pacotes/macos/construir-macos.sh com o clang das Xcode Command Line Tools.

#import <Cocoa/Cocoa.h>

@interface Lancador : NSObject <NSApplicationDelegate>
@property(nonatomic) BOOL recebeuFicheiros;
@property(nonatomic) NSInteger abertos;
@end

@implementation Lancador

// O purple-pen ao lado deste executável.
- (NSURL *)programa {
    NSString *pasta = [[[NSBundle mainBundle] executablePath] stringByDeletingLastPathComponent];
    return [NSURL fileURLWithPath:[pasta stringByAppendingPathComponent:@"purple-pen"]];
}

- (void)arrancar:(NSArray<NSString *> *)argumentos {
    NSTask *tarefa = [[NSTask alloc] init];
    tarefa.executableURL = [self programa];
    tarefa.arguments = argumentos;
    __weak Lancador *fraco = self;
    tarefa.terminationHandler = ^(NSTask *t) {
        (void)t;
        dispatch_async(dispatch_get_main_queue(), ^{
            [fraco fechou];
        });
    };
    NSError *erro = nil;
    if ([tarefa launchAndReturnError:&erro]) {
        self.abertos += 1;
    } else {
        NSLog(@"Purple Pen: o programa não arrancou: %@", erro);
    }
}

- (void)fechou {
    self.abertos -= 1;
    [self terminarSeVazio];
}

- (void)terminarSeVazio {
    if (self.abertos <= 0) {
        [NSApp terminate:nil];
    }
}

// Os ficheiros abertos no Finder, no arranque ou depois.
- (void)application:(NSApplication *)aplicacao openURLs:(NSArray<NSURL *> *)enderecos {
    (void)aplicacao;
    self.recebeuFicheiros = YES;
    for (NSURL *endereco in enderecos) {
        if (endereco.isFileURL) {
            [self arrancar:@[ endereco.path ]];
        }
    }
    [self terminarSeVazio];
}

- (void)applicationDidFinishLaunching:(NSNotification *)notificacao {
    (void)notificacao;
    // Sem ícone na Dock: a janela é a do purple-pen.
    [NSApp setActivationPolicy:NSApplicationActivationPolicyAccessory];
    // Os ficheiros do arranque chegam por openURLs; espera um instante por eles antes de arrancar sem ficheiro.
    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.5 * NSEC_PER_SEC)), dispatch_get_main_queue(), ^{
        if (!self.recebeuFicheiros) {
            NSMutableArray<NSString *> *argumentos = [NSMutableArray array];
            NSArray<NSString *> *todos = [[NSProcessInfo processInfo] arguments];
            for (NSUInteger i = 1; i < todos.count; i++) {
                // -psn_...: o número de processo que versões antigas do macOS acrescentam.
                if (![todos[i] hasPrefix:@"-psn_"]) {
                    [argumentos addObject:todos[i]];
                }
            }
            [self arrancar:argumentos];
            [self terminarSeVazio];
        }
    });
}

@end

int main(int argc, const char *argv[]) {
    (void)argc;
    (void)argv;
    @autoreleasepool {
        NSApplication *aplicacao = [NSApplication sharedApplication];
        Lancador *lancador = [[Lancador alloc] init];
        aplicacao.delegate = lancador;
        [aplicacao run];
    }
    return 0;
}
