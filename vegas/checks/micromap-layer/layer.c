/* A Vulkan layer that lets a driver without VK_EXT_opacity_micromap seem to have it, for the tests of
 * engine/nvforever/src/vegas_ray_maps.rs on machines without such a card. SPDX: GPL-3.0-or-later.
 *
 * It takes the extension's calls, takes what belongs to it out of the others before the driver sees them,
 * and, once the GPU is done with a build, reads the micromap's input back and says what is wrong with it.
 * It does not trace with micromaps: rays go on as without. Vulkan's own validation layer, which knows the
 * extension, goes above it. See README.md.
 *
 * Only for drivers whose buffer addresses are the CPU's (lavapipe): the inputs are read through them. */
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define VK_NO_PROTOTYPES
#include <vulkan/vulkan.h>
#include <vulkan/vk_layer.h>

#define OUT __attribute__((visibility("default")))
#define MOST 8

static VkInstance instance;
static PFN_vkGetInstanceProcAddr next_instance;
static struct Dev {
    VkDevice device;
    PFN_vkGetDeviceProcAddr next;
    PFN_vkQueueWaitIdle wait;
} devs[MOST];
static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;

static struct { uint32_t micromaps, builds, with, strange, faults; uint64_t triangles, open, solid, unknown; } sum;

struct Map { uint64_t size; int built; struct Map *next; };
static struct Map *maps;
struct Pending { VkMicromapBuildInfoEXT info; VkMicromapUsageEXT usage; };
struct Tie { uint64_t index; uint32_t count, usage; };
static struct Pending pending[4096];
static struct Tie ties[4096];
static int npending, nties;

static void fault(const char *what, uint64_t a, uint64_t b) {
    sum.faults++;
    fprintf(stderr, "micromap-layer: FAULT: %s (%llu, %llu)\n", what, (unsigned long long)a, (unsigned long long)b);
}
static void __attribute__((destructor)) tell(void) {
    if (sum.micromaps)
        fprintf(stderr, "micromap-layer: %u micromaps made, %u built, %u structures built with one (%u under another number), %llu triangles; small ones %llu open, %llu solid, %llu not known; %u faults\n", sum.micromaps, sum.builds, sum.with, sum.strange,
                (unsigned long long)sum.triangles, (unsigned long long)sum.open, (unsigned long long)sum.solid, (unsigned long long)sum.unknown, sum.faults);
}

static struct Dev *dev(void *any) {
    /* The loader's table is the first word of every handle. */
    for (int i = 0; i < MOST; i++)
        if (devs[i].device && *(void **)devs[i].device == *(void **)any) return &devs[i];
    return &devs[0];
}
#define NEXT(d, name) ((PFN_##name)(d)->next((d)->device, #name))

/* --- The extension's own calls. --- */
static VKAPI_ATTR VkResult VKAPI_CALL create_micromap(VkDevice d, const VkMicromapCreateInfoEXT *i, const VkAllocationCallbacks *a, VkMicromapEXT *out) {
    struct Map *m = calloc(1, sizeof *m);
    m->size = i->size;
    if (i->offset % 256) fault("a micromap at no multiple of 256", i->offset, 0);
    sum.micromaps++;
    pthread_mutex_lock(&lock);
    m->next = maps;
    maps = m;
    pthread_mutex_unlock(&lock);
    *out = (VkMicromapEXT)(uintptr_t)m;
    return VK_SUCCESS;
}
static VKAPI_ATTR void VKAPI_CALL destroy_micromap(VkDevice d, VkMicromapEXT m, const VkAllocationCallbacks *a) {
    pthread_mutex_lock(&lock);
    for (struct Map **at = &maps; *at; at = &(*at)->next)
        if (*at == (struct Map *)(uintptr_t)m) { struct Map *gone = *at; *at = gone->next; free(gone); break; }
    pthread_mutex_unlock(&lock);
}
/* Whether a structure may carry it. Validation layers of 2024 and before give their own number for it
 * there, not ours: those are only counted. */
static int unbuilt(VkMicromapEXT m) {
    struct Map *at = maps;
    while (at && at != (struct Map *)(uintptr_t)m) at = at->next;
    if (!at) sum.strange++;
    return at && !at->built;
}

static uint64_t bytes_of(const VkMicromapUsageEXT *u) {
    uint64_t each = ((2ull << (2 * u->subdivisionLevel)) + 7) / 8;
    return (u->count * each + 256 + 255) & ~255ull;
}
static VKAPI_ATTR void VKAPI_CALL sizes(VkDevice d, VkAccelerationStructureBuildTypeKHR t, const VkMicromapBuildInfoEXT *i, VkMicromapBuildSizesInfoEXT *out) {
    out->micromapSize = bytes_of(i->pUsageCounts);
    out->buildScratchSize = 1000;
    out->discardable = VK_FALSE;
}
static VKAPI_ATTR void VKAPI_CALL build_micromaps(VkCommandBuffer c, uint32_t n, const VkMicromapBuildInfoEXT *i) {
    pthread_mutex_lock(&lock);
    for (; n--; i++) {
        struct Map *m = (struct Map *)(uintptr_t)i->dstMicromap;
        if (i->data.deviceAddress % 256 || i->triangleArray.deviceAddress % 256 || i->scratchData.deviceAddress % 256) fault("an input at no multiple of 256", i->data.deviceAddress, i->triangleArray.deviceAddress);
        if (i->usageCountsCount != 1 || !i->pUsageCounts || !m) { fault("one usage count is expected", i->usageCountsCount, 0); continue; }
        if (bytes_of(i->pUsageCounts) > m->size) fault("a micromap too small for what is built into it", bytes_of(i->pUsageCounts), m->size);
        if (npending < 4096) { pending[npending].info = *i; pending[npending++].usage = *i->pUsageCounts; }
        m->built = 1;
        sum.builds++;
    }
    pthread_mutex_unlock(&lock);
}

/* --- What the inputs say, once they are written. --- */
static void judge(void) {
    pthread_mutex_lock(&lock);
    for (int p = 0; p < npending; p++) {
        const VkMicromapUsageEXT *u = &pending[p].usage;
        const VkMicromapTriangleEXT *t = (const void *)(uintptr_t)pending[p].info.triangleArray.deviceAddress;
        const uint8_t *data = (const void *)(uintptr_t)pending[p].info.data.deviceAddress;
        uint64_t end = 0;
        for (uint32_t k = 0; k < u->count; k++) {
            if (t[k].subdivisionLevel != u->subdivisionLevel || t[k].format != u->format) { fault("a triangle not as its usage count says", t[k].subdivisionLevel, t[k].format); break; }
            uint64_t small = 1ull << (2 * u->subdivisionLevel);
            if (k && t[k].dataOffset < end) fault("a triangle's states over the last one's", t[k].dataOffset, end);
            end = t[k].dataOffset + (small * 2 + 7) / 8;
            for (uint64_t s = 0; s < small; s++) switch (data[t[k].dataOffset + s / 4] >> (s % 4 * 2) & 3) {
                case 0: sum.open++; break;
                case 1: sum.solid++; break;
                case 2: fault("a state of its own (unknown, taken for open)", k, s); break;
                default: sum.unknown++;
            }
        }
        sum.triangles += u->count;
    }
    for (int p = 0; p < nties; p++) {
        const uint32_t *index = (const void *)(uintptr_t)ties[p].index;
        for (uint32_t k = 0; k < ties[p].count; k++)
            if (index[k] >= ties[p].usage) { fault("a triangle of a structure whose micromap triangle is not there", k, index[k]); break; }
    }
    npending = nties = 0;
    pthread_mutex_unlock(&lock);
}
static VKAPI_ATTR VkResult VKAPI_CALL submit(VkQueue q, uint32_t n, const VkSubmitInfo *s, VkFence f) {
    struct Dev *d = dev(q);
    VkResult r = NEXT(d, vkQueueSubmit)(q, n, s, f);
    if (r == VK_SUCCESS && (npending || nties)) { d->wait(q); judge(); }
    return r;
}

/* --- Structures: their geometries without the extension's part. --- */
static VkAccelerationStructureGeometryKHR *plain(const VkAccelerationStructureBuildGeometryInfoKHR *i, const VkAccelerationStructureBuildRangeInfoKHR *ranges) {
    VkAccelerationStructureGeometryKHR *g = malloc(sizeof *g * (i->geometryCount + 1));
    for (uint32_t k = 0; k < i->geometryCount; k++) {
        g[k] = i->pGeometries ? i->pGeometries[k] : *i->ppGeometries[k];
        if (g[k].geometryType != VK_GEOMETRY_TYPE_TRIANGLES_KHR) continue;
        const VkAccelerationStructureTrianglesOpacityMicromapEXT *m = g[k].geometry.triangles.pNext;
        if (!m || m->sType != VK_STRUCTURE_TYPE_ACCELERATION_STRUCTURE_TRIANGLES_OPACITY_MICROMAP_EXT) continue;
        g[k].geometry.triangles.pNext = m->pNext;
        if (g[k].flags & VK_GEOMETRY_OPAQUE_BIT_KHR) fault("a micromap on a structure that is whole", 0, 0);
        if (ranges) {
            sum.with++;
            pthread_mutex_lock(&lock);
            if (unbuilt(m->micromap)) fault("a structure with a micromap that was not built", 0, 0);
            if (m->indexType != VK_INDEX_TYPE_UINT32 || m->indexStride != 4) fault("numbers of 32 bits are expected", m->indexType, m->indexStride);
            if (nties < 4096) ties[nties++] = (struct Tie){ m->indexBuffer.deviceAddress, ranges[k].primitiveCount, m->pUsageCounts->count };
            pthread_mutex_unlock(&lock);
        }
    }
    return g;
}
static VKAPI_ATTR void VKAPI_CALL structure_sizes(VkDevice h, VkAccelerationStructureBuildTypeKHR t, const VkAccelerationStructureBuildGeometryInfoKHR *i, const uint32_t *most, VkAccelerationStructureBuildSizesInfoKHR *out) {
    struct Dev *d = dev(h);
    VkAccelerationStructureBuildGeometryInfoKHR info = *i;
    VkAccelerationStructureGeometryKHR *g = plain(i, NULL);
    info.pGeometries = g;
    info.ppGeometries = NULL;
    NEXT(d, vkGetAccelerationStructureBuildSizesKHR)(h, t, &info, most, out);
    free(g);
}
static VKAPI_ATTR void VKAPI_CALL build_structures(VkCommandBuffer c, uint32_t n, const VkAccelerationStructureBuildGeometryInfoKHR *i, const VkAccelerationStructureBuildRangeInfoKHR *const *ranges) {
    struct Dev *d = dev(c);
    VkAccelerationStructureBuildGeometryInfoKHR *all = malloc(sizeof *all * (n + 1));
    for (uint32_t k = 0; k < n; k++) {
        all[k] = i[k];
        all[k].pGeometries = plain(&i[k], ranges[k]);
        all[k].ppGeometries = NULL;
    }
    NEXT(d, vkCmdBuildAccelerationStructuresKHR)(c, n, all, ranges);
    for (uint32_t k = 0; k < n; k++) free((void *)all[k].pGeometries);
    free(all);
}
static VKAPI_ATTR VkResult VKAPI_CALL create_buffer(VkDevice h, const VkBufferCreateInfo *i, const VkAllocationCallbacks *a, VkBuffer *out) {
    VkBufferCreateInfo info = *i;
    info.usage &= ~(VK_BUFFER_USAGE_MICROMAP_BUILD_INPUT_READ_ONLY_BIT_EXT | VK_BUFFER_USAGE_MICROMAP_STORAGE_BIT_EXT);
    return NEXT(dev(h), vkCreateBuffer)(h, &info, a, out);
}

/* --- What the card is said to have. --- */
#define BELOW(name) ((PFN_##name)next_instance(instance, #name))
static VKAPI_ATTR VkResult VKAPI_CALL extensions(VkPhysicalDevice p, const char *layer, uint32_t *n, VkExtensionProperties *out) {
    uint32_t below = 0;
    if (layer) { *n = 0; return VK_SUCCESS; }
    VkResult r = BELOW(vkEnumerateDeviceExtensionProperties)(p, NULL, &below, NULL);
    if (r != VK_SUCCESS || !out) { *n = below + 1; return r; }
    if (*n < below + 1) return VK_INCOMPLETE;
    r = BELOW(vkEnumerateDeviceExtensionProperties)(p, NULL, &below, out);
    memset(&out[below], 0, sizeof *out);
    strcpy(out[below].extensionName, VK_EXT_OPACITY_MICROMAP_EXTENSION_NAME);
    out[below].specVersion = VK_EXT_OPACITY_MICROMAP_SPEC_VERSION;
    *n = below + 1;
    return r;
}
static VKAPI_ATTR void VKAPI_CALL features(VkPhysicalDevice p, VkPhysicalDeviceFeatures2 *f) {
    BELOW(vkGetPhysicalDeviceFeatures2)(p, f);
    for (VkBaseOutStructure *s = f->pNext; s; s = s->pNext)
        if (s->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_OPACITY_MICROMAP_FEATURES_EXT) ((VkPhysicalDeviceOpacityMicromapFeaturesEXT *)s)->micromap = VK_TRUE;
}
static VKAPI_ATTR void VKAPI_CALL properties(VkPhysicalDevice p, VkPhysicalDeviceProperties2 *f) {
    BELOW(vkGetPhysicalDeviceProperties2)(p, f);
    for (VkBaseOutStructure *s = f->pNext; s; s = s->pNext)
        if (s->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_OPACITY_MICROMAP_PROPERTIES_EXT) {
            ((VkPhysicalDeviceOpacityMicromapPropertiesEXT *)s)->maxOpacity2StateSubdivisionLevel = 12;
            ((VkPhysicalDeviceOpacityMicromapPropertiesEXT *)s)->maxOpacity4StateSubdivisionLevel = 12;
        }
}

/* --- A layer's own duties. --- */
static VKAPI_ATTR VkResult VKAPI_CALL create_instance(const VkInstanceCreateInfo *i, const VkAllocationCallbacks *a, VkInstance *out) {
    VkLayerInstanceCreateInfo *link = (void *)i->pNext;
    while (link && !(link->sType == VK_STRUCTURE_TYPE_LOADER_INSTANCE_CREATE_INFO && link->function == VK_LAYER_LINK_INFO)) link = (void *)link->pNext;
    if (!link) return VK_ERROR_INITIALIZATION_FAILED;
    next_instance = link->u.pLayerInfo->pfnNextGetInstanceProcAddr;
    link->u.pLayerInfo = link->u.pLayerInfo->pNext;
    VkResult r = ((PFN_vkCreateInstance)next_instance(NULL, "vkCreateInstance"))(i, a, out);
    if (r == VK_SUCCESS) instance = *out;
    return r;
}
static VKAPI_ATTR VkResult VKAPI_CALL create_device(VkPhysicalDevice p, const VkDeviceCreateInfo *i, const VkAllocationCallbacks *a, VkDevice *out) {
    VkLayerDeviceCreateInfo *link = (void *)i->pNext;
    while (link && !(link->sType == VK_STRUCTURE_TYPE_LOADER_DEVICE_CREATE_INFO && link->function == VK_LAYER_LINK_INFO)) link = (void *)link->pNext;
    if (!link) return VK_ERROR_INITIALIZATION_FAILED;
    PFN_vkGetDeviceProcAddr next = link->u.pLayerInfo->pfnNextGetDeviceProcAddr;
    link->u.pLayerInfo = link->u.pLayerInfo->pNext;
    VkDeviceCreateInfo info = *i;
    const char **names = malloc(sizeof *names * (i->enabledExtensionCount + 1));
    int sync = 0, has = 0;
    info.enabledExtensionCount = 0;
    for (uint32_t k = 0; k < i->enabledExtensionCount; k++) {
        sync |= !strcmp(i->ppEnabledExtensionNames[k], VK_KHR_SYNCHRONIZATION_2_EXTENSION_NAME);
        if (!strcmp(i->ppEnabledExtensionNames[k], VK_EXT_OPACITY_MICROMAP_EXTENSION_NAME)) has = 1;
        else names[info.enabledExtensionCount++] = i->ppEnabledExtensionNames[k];
    }
    if (has && !sync) fault("the extension without VK_KHR_synchronization2", 0, 0);
    info.ppEnabledExtensionNames = names;
    /* The feature's structure out of the chain for this call. */
    VkBaseOutStructure *before = NULL, *taken = NULL;
    for (VkBaseOutStructure *s = (void *)&info; s->pNext; s = s->pNext)
        if (s->pNext->sType == VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_OPACITY_MICROMAP_FEATURES_EXT) {
            before = s; taken = s->pNext; s->pNext = taken->pNext;
            break;
        }
    if (has != (taken && ((VkPhysicalDeviceOpacityMicromapFeaturesEXT *)taken)->micromap)) fault("the extension without its feature, or the other way about", has, taken != NULL);
    VkResult r = ((PFN_vkCreateDevice)next_instance(instance, "vkCreateDevice"))(p, &info, a, out);
    if (taken) before->pNext = taken;
    free(names);
    if (r == VK_SUCCESS)
        for (int k = 0; k < MOST; k++)
            if (!devs[k].device) {
                devs[k] = (struct Dev){ *out, next, (PFN_vkQueueWaitIdle)next(*out, "vkQueueWaitIdle") };
                fprintf(stderr, "micromap-layer: a device %s the extension\n", has ? "with" : "without");
                break;
            }
    return r;
}
static VKAPI_ATTR void VKAPI_CALL destroy_device(VkDevice h, const VkAllocationCallbacks *a) {
    if (!h) return;
    struct Dev *d = dev(h);
    PFN_vkDestroyDevice destroy = NEXT(d, vkDestroyDevice);
    d->device = NULL;
    destroy(h, a);
}

OUT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_device(VkDevice h, const char *name);
OUT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_instance(VkInstance h, const char *name);
static PFN_vkVoidFunction ours(const char *name) {
    static const struct { const char *name; PFN_vkVoidFunction to; } all[] = {
#define F(n, f) { #n, (PFN_vkVoidFunction)f }
        F(vkGetDeviceProcAddr, layer_device), F(vkDestroyDevice, destroy_device), F(vkCreateBuffer, create_buffer), F(vkQueueSubmit, submit),
        F(vkGetAccelerationStructureBuildSizesKHR, structure_sizes), F(vkCmdBuildAccelerationStructuresKHR, build_structures),
        F(vkCreateMicromapEXT, create_micromap), F(vkDestroyMicromapEXT, destroy_micromap), F(vkGetMicromapBuildSizesEXT, sizes), F(vkCmdBuildMicromapsEXT, build_micromaps),
    };
    for (size_t k = 0; k < sizeof all / sizeof *all; k++)
        if (!strcmp(all[k].name, name)) return all[k].to;
    return NULL;
}
OUT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_device(VkDevice h, const char *name) {
    PFN_vkVoidFunction f = ours(name);
    return f ? f : h ? dev(h)->next(h, name) : NULL;
}
OUT VKAPI_ATTR PFN_vkVoidFunction VKAPI_CALL layer_instance(VkInstance h, const char *name) {
    static const struct { const char *name; PFN_vkVoidFunction to; } all[] = {
        F(vkGetInstanceProcAddr, layer_instance), F(vkCreateInstance, create_instance), F(vkCreateDevice, create_device), F(vkEnumerateDeviceExtensionProperties, extensions),
        F(vkGetPhysicalDeviceFeatures2, features), F(vkGetPhysicalDeviceFeatures2KHR, features), F(vkGetPhysicalDeviceProperties2, properties), F(vkGetPhysicalDeviceProperties2KHR, properties),
    };
    for (size_t k = 0; k < sizeof all / sizeof *all; k++)
        if (!strcmp(all[k].name, name)) return all[k].to;
    PFN_vkVoidFunction f = ours(name);
    return f ? f : next_instance ? next_instance(h, name) : NULL;
}
OUT VKAPI_ATTR VkResult VKAPI_CALL vkNegotiateLoaderLayerInterfaceVersion(VkNegotiateLayerInterface *n) {
    n->loaderLayerInterfaceVersion = 2;
    n->pfnGetInstanceProcAddr = layer_instance;
    n->pfnGetDeviceProcAddr = layer_device;
    n->pfnGetPhysicalDeviceProcAddr = NULL;
    return VK_SUCCESS;
}
