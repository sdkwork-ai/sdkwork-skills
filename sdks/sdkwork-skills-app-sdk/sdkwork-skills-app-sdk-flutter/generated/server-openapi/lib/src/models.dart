Map<String, dynamic>? _sdkworkAsMap(dynamic value) {
  if (value is Map<String, dynamic>) {
    return value;
  }
  if (value is Map) {
    return value.map((key, item) => MapEntry(key.toString(), item));
  }
  return null;
}

List<dynamic>? _sdkworkAsList(dynamic value) {
  return value is List ? value : null;
}

class SdkWorkApiResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkApiResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkApiResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkApiResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkApiResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkApiResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SdkWorkResourceData {
  final Map<String, dynamic> item;

  SdkWorkResourceData({
    required this.item
  });

  factory SdkWorkResourceData.fromJson(Map<String, dynamic> json) {
    return SdkWorkResourceData(
      item: (() {
        final map = _sdkworkAsMap(json['item']);
        if (map == null) {
          throw FormatException('SdkWorkResourceData.item is required');
        }
        return map;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'item': item,
    };
  }
}

class SdkWorkPageData {
  final List<Map<String, dynamic>> items;
  final PageInfo pageInfo;

  SdkWorkPageData({
    required this.items,
    required this.pageInfo
  });

  factory SdkWorkPageData.fromJson(Map<String, dynamic> json) {
    return SdkWorkPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SdkWorkPageData.items is required');
        }
        return list
            .map((item) => _sdkworkAsMap(item))
            .whereType<Map<String, dynamic>>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SdkWorkPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SdkWorkCommandData {
  final bool accepted;
  final String? resourceId;
  final String? status;

  SdkWorkCommandData({
    required this.accepted,
    this.resourceId,
    this.status
  });

  factory SdkWorkCommandData.fromJson(Map<String, dynamic> json) {
    return SdkWorkCommandData(
      accepted: (() {
        final value = json['accepted'];
        if (value is! bool) {
          throw FormatException('SdkWorkCommandData.accepted is required');
        }
        return value;
      })(),
      resourceId: json['resourceId']?.toString(),
      status: json['status']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'accepted': accepted,
      'resourceId': resourceId,
      'status': status,
    };
  }
}

class PageInfo {
  final String mode;
  final int? page;
  final int? pageSize;
  final String? totalItems;
  final int? totalPages;
  final String? nextCursor;
  final bool? hasMore;

  PageInfo({
    required this.mode,
    this.page,
    this.pageSize,
    this.totalItems,
    this.totalPages,
    this.nextCursor,
    this.hasMore
  });

  factory PageInfo.fromJson(Map<String, dynamic> json) {
    return PageInfo(
      mode: (() {
        final value = json['mode']?.toString();
        if (value == null) {
          throw FormatException('PageInfo.mode is required');
        }
        return value;
      })(),
      page: json['page'] is int ? json['page'] : null,
      pageSize: json['pageSize'] is int ? json['pageSize'] : null,
      totalItems: json['totalItems']?.toString(),
      totalPages: json['totalPages'] is int ? json['totalPages'] : null,
      nextCursor: json['nextCursor']?.toString(),
      hasMore: json['hasMore'] is bool ? json['hasMore'] : null
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'mode': mode,
      'page': page,
      'pageSize': pageSize,
      'totalItems': totalItems,
      'totalPages': totalPages,
      'nextCursor': nextCursor,
      'hasMore': hasMore,
    };
  }
}

class ProblemDetail {
  final String type;
  final String title;
  final int status;
  final String? detail;
  final String? instance;
  final int code;
  final String traceId;
  final String? i18nKey;
  final String? locale;
  final List<FieldError>? errors;

  ProblemDetail({
    required this.type,
    required this.title,
    required this.status,
    this.detail,
    this.instance,
    required this.code,
    required this.traceId,
    this.i18nKey,
    this.locale,
    this.errors
  });

  factory ProblemDetail.fromJson(Map<String, dynamic> json) {
    return ProblemDetail(
      type: (() {
        final value = json['type']?.toString();
        if (value == null) {
          throw FormatException('ProblemDetail.type is required');
        }
        return value;
      })(),
      title: (() {
        final value = json['title']?.toString();
        if (value == null) {
          throw FormatException('ProblemDetail.title is required');
        }
        return value;
      })(),
      status: (() {
        final value = json['status'];
        if (value is! int) {
          throw FormatException('ProblemDetail.status is required');
        }
        return value;
      })(),
      detail: json['detail']?.toString(),
      instance: json['instance']?.toString(),
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('ProblemDetail.code is required');
        }
        return value;
      })(),
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('ProblemDetail.traceId is required');
        }
        return value;
      })(),
      i18nKey: json['i18nKey']?.toString(),
      locale: json['locale']?.toString(),
      errors: (() {
        final list = _sdkworkAsList(json['errors']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : FieldError.fromJson(map);
      })())
            .whereType<FieldError>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'type': type,
      'title': title,
      'status': status,
      'detail': detail,
      'instance': instance,
      'code': code,
      'traceId': traceId,
      'i18nKey': i18nKey,
      'locale': locale,
      'errors': errors?.map((item) => item.toJson()).toList(),
    };
  }
}

class FieldError {
  final String field;
  final String message;
  final int? code;
  final String? i18nKey;
  final Map<String, dynamic>? params;

  FieldError({
    required this.field,
    required this.message,
    this.code,
    this.i18nKey,
    this.params
  });

  factory FieldError.fromJson(Map<String, dynamic> json) {
    return FieldError(
      field: (() {
        final value = json['field']?.toString();
        if (value == null) {
          throw FormatException('FieldError.field is required');
        }
        return value;
      })(),
      message: (() {
        final value = json['message']?.toString();
        if (value == null) {
          throw FormatException('FieldError.message is required');
        }
        return value;
      })(),
      code: json['code'] is int ? json['code'] : null,
      i18nKey: json['i18nKey']?.toString(),
      params: (() {
        final map = _sdkworkAsMap(json['params']);
        if (map == null) {
          return null;
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'field': field,
      'message': message,
      'code': code,
      'i18nKey': i18nKey,
      'params': params?.map((key, item) => MapEntry(key, item)),
    };
  }
}

class SdkWorkResourceResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkResourceResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkResourceResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkResourceResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkResourceResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkResourceResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SdkWorkListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkListResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SdkWorkCommandResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SdkWorkCommandResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SdkWorkCommandResponse.fromJson(Map<String, dynamic> json) {
    return SdkWorkCommandResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SdkWorkCommandResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SdkWorkCommandResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillArtifactDriveFileSource implements SkillArtifactSource {
  final String kind;
  final String driveUri;
  final String checksumSha256;
  final String? sizeBytes;

  SkillArtifactDriveFileSource({
    required this.kind,
    required this.driveUri,
    required this.checksumSha256,
    this.sizeBytes
  });

  factory SkillArtifactDriveFileSource.fromJson(Map<String, dynamic> json) {
    return SkillArtifactDriveFileSource(
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactDriveFileSource.kind is required');
        }
        return value;
      })(),
      driveUri: (() {
        final value = json['driveUri']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactDriveFileSource.driveUri is required');
        }
        return value;
      })(),
      checksumSha256: (() {
        final value = json['checksumSha256']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactDriveFileSource.checksumSha256 is required');
        }
        return value;
      })(),
      sizeBytes: json['sizeBytes']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'kind': kind,
      'driveUri': driveUri,
      'checksumSha256': checksumSha256,
      'sizeBytes': sizeBytes,
    };
  }
}

class SkillArtifactDriveDirectorySource implements SkillArtifactSource {
  final String kind;
  final String driveUri;

  SkillArtifactDriveDirectorySource({
    required this.kind,
    required this.driveUri
  });

  factory SkillArtifactDriveDirectorySource.fromJson(Map<String, dynamic> json) {
    return SkillArtifactDriveDirectorySource(
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactDriveDirectorySource.kind is required');
        }
        return value;
      })(),
      driveUri: (() {
        final value = json['driveUri']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactDriveDirectorySource.driveUri is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'kind': kind,
      'driveUri': driveUri,
    };
  }
}

class SkillArtifactGitSource implements SkillArtifactSource {
  final String kind;
  final String repositoryUrl;
  final String repositoryPath;
  final String? gitRef;

  SkillArtifactGitSource({
    required this.kind,
    required this.repositoryUrl,
    required this.repositoryPath,
    this.gitRef
  });

  factory SkillArtifactGitSource.fromJson(Map<String, dynamic> json) {
    return SkillArtifactGitSource(
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactGitSource.kind is required');
        }
        return value;
      })(),
      repositoryUrl: (() {
        final value = json['repositoryUrl']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactGitSource.repositoryUrl is required');
        }
        return value;
      })(),
      repositoryPath: (() {
        final value = json['repositoryPath']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactGitSource.repositoryPath is required');
        }
        return value;
      })(),
      gitRef: json['gitRef']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'kind': kind,
      'repositoryUrl': repositoryUrl,
      'repositoryPath': repositoryPath,
      'gitRef': gitRef,
    };
  }
}

class SkillArtifactUploadSource implements SkillArtifactSource {
  final String kind;
  final String storageKey;
  final String checksumSha256;
  final String sizeBytes;

  SkillArtifactUploadSource({
    required this.kind,
    required this.storageKey,
    required this.checksumSha256,
    required this.sizeBytes
  });

  factory SkillArtifactUploadSource.fromJson(Map<String, dynamic> json) {
    return SkillArtifactUploadSource(
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactUploadSource.kind is required');
        }
        return value;
      })(),
      storageKey: (() {
        final value = json['storageKey']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactUploadSource.storageKey is required');
        }
        return value;
      })(),
      checksumSha256: (() {
        final value = json['checksumSha256']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactUploadSource.checksumSha256 is required');
        }
        return value;
      })(),
      sizeBytes: (() {
        final value = json['sizeBytes']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactUploadSource.sizeBytes is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'kind': kind,
      'storageKey': storageKey,
      'checksumSha256': checksumSha256,
      'sizeBytes': sizeBytes,
    };
  }
}

abstract class SkillArtifactSource {
  const SkillArtifactSource();

  factory SkillArtifactSource.fromJson(Map<String, dynamic> json) {
    switch (json['kind']?.toString()) {
      case 'drive_file':
        return SkillArtifactDriveFileSource.fromJson(json);
      case 'drive_directory':
        return SkillArtifactDriveDirectorySource.fromJson(json);
      case 'git':
        return SkillArtifactGitSource.fromJson(json);
      case 'upload':
        return SkillArtifactUploadSource.fromJson(json);
      default:
        return UnknownSkillArtifactSource(json);
    }
  }

  Map<String, dynamic> toJson();
}

class UnknownSkillArtifactSource implements SkillArtifactSource {
  final Map<String, dynamic> raw;

  const UnknownSkillArtifactSource(this.raw);

  @override
  Map<String, dynamic> toJson() {
    return raw;
  }
}

class SkillRecord {
  final String id;
  final String uuid;
  final String tenantId;
  final String organizationId;
  final String skillKey;
  final String packageId;
  final String name;
  final String? summary;
  final String? description;
  final String marketStatus;
  final String visibility;
  final String reviewStatus;
  final List<String> categories;
  final bool enabled;
  final bool featured;
  final String installCount;
  final List<String> tags;
  final List<String> allowedRoleCodes;
  final String version;
  final String createdAt;
  final String updatedAt;
  final String? deletedAt;

  SkillRecord({
    required this.id,
    required this.uuid,
    required this.tenantId,
    required this.organizationId,
    required this.skillKey,
    required this.packageId,
    required this.name,
    this.summary,
    this.description,
    required this.marketStatus,
    required this.visibility,
    required this.reviewStatus,
    required this.categories,
    required this.enabled,
    required this.featured,
    required this.installCount,
    required this.tags,
    required this.allowedRoleCodes,
    required this.version,
    required this.createdAt,
    required this.updatedAt,
    this.deletedAt
  });

  factory SkillRecord.fromJson(Map<String, dynamic> json) {
    return SkillRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.uuid is required');
        }
        return value;
      })(),
      tenantId: (() {
        final value = json['tenantId']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.tenantId is required');
        }
        return value;
      })(),
      organizationId: (() {
        final value = json['organizationId']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.organizationId is required');
        }
        return value;
      })(),
      skillKey: (() {
        final value = json['skillKey']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.skillKey is required');
        }
        return value;
      })(),
      packageId: (() {
        final value = json['packageId']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.packageId is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.name is required');
        }
        return value;
      })(),
      summary: json['summary']?.toString(),
      description: json['description']?.toString(),
      marketStatus: (() {
        final value = json['marketStatus']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.marketStatus is required');
        }
        return value;
      })(),
      visibility: (() {
        final value = json['visibility']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.visibility is required');
        }
        return value;
      })(),
      reviewStatus: (() {
        final value = json['reviewStatus']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.reviewStatus is required');
        }
        return value;
      })(),
      categories: (() {
        final list = _sdkworkAsList(json['categories']);
        if (list == null) {
          throw FormatException('SkillRecord.categories is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      enabled: (() {
        final value = json['enabled'];
        if (value is! bool) {
          throw FormatException('SkillRecord.enabled is required');
        }
        return value;
      })(),
      featured: (() {
        final value = json['featured'];
        if (value is! bool) {
          throw FormatException('SkillRecord.featured is required');
        }
        return value;
      })(),
      installCount: (() {
        final value = json['installCount']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.installCount is required');
        }
        return value;
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          throw FormatException('SkillRecord.tags is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowedRoleCodes']);
        if (list == null) {
          throw FormatException('SkillRecord.allowedRoleCodes is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      version: (() {
        final value = json['version']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.version is required');
        }
        return value;
      })(),
      createdAt: (() {
        final value = json['createdAt']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.createdAt is required');
        }
        return value;
      })(),
      updatedAt: (() {
        final value = json['updatedAt']?.toString();
        if (value == null) {
          throw FormatException('SkillRecord.updatedAt is required');
        }
        return value;
      })(),
      deletedAt: json['deletedAt']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'tenantId': tenantId,
      'organizationId': organizationId,
      'skillKey': skillKey,
      'packageId': packageId,
      'name': name,
      'summary': summary,
      'description': description,
      'marketStatus': marketStatus,
      'visibility': visibility,
      'reviewStatus': reviewStatus,
      'categories': categories.map((item) => item).toList(),
      'enabled': enabled,
      'featured': featured,
      'installCount': installCount,
      'tags': tags.map((item) => item).toList(),
      'allowedRoleCodes': allowedRoleCodes.map((item) => item).toList(),
      'version': version,
      'createdAt': createdAt,
      'updatedAt': updatedAt,
      'deletedAt': deletedAt,
    };
  }
}

class SkillPackageRecord {
  final String id;
  final String uuid;
  final String tenantId;
  final String organizationId;
  final String ownerUserId;
  final String skillKey;
  final String packageKey;
  final String code;
  final String displayName;
  final String? summary;
  final String? description;
  final List<String> categories;
  final List<String> tags;
  final List<String> allowedRoleCodes;
  final String coverRef;
  final List<String> screenshotRefs;
  final String status;
  final String visibility;
  final bool featured;
  final int sortWeight;
  final String version;
  final String createdAt;
  final String updatedAt;
  final String? deletedAt;

  SkillPackageRecord({
    required this.id,
    required this.uuid,
    required this.tenantId,
    required this.organizationId,
    required this.ownerUserId,
    required this.skillKey,
    required this.packageKey,
    required this.code,
    required this.displayName,
    this.summary,
    this.description,
    required this.categories,
    required this.tags,
    required this.allowedRoleCodes,
    required this.coverRef,
    required this.screenshotRefs,
    required this.status,
    required this.visibility,
    required this.featured,
    required this.sortWeight,
    required this.version,
    required this.createdAt,
    required this.updatedAt,
    this.deletedAt
  });

  factory SkillPackageRecord.fromJson(Map<String, dynamic> json) {
    return SkillPackageRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.uuid is required');
        }
        return value;
      })(),
      tenantId: (() {
        final value = json['tenantId']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.tenantId is required');
        }
        return value;
      })(),
      organizationId: (() {
        final value = json['organizationId']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.organizationId is required');
        }
        return value;
      })(),
      ownerUserId: (() {
        final value = json['ownerUserId']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.ownerUserId is required');
        }
        return value;
      })(),
      skillKey: (() {
        final value = json['skillKey']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.skillKey is required');
        }
        return value;
      })(),
      packageKey: (() {
        final value = json['packageKey']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.packageKey is required');
        }
        return value;
      })(),
      code: (() {
        final value = json['code']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.code is required');
        }
        return value;
      })(),
      displayName: (() {
        final value = json['displayName']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.displayName is required');
        }
        return value;
      })(),
      summary: json['summary']?.toString(),
      description: json['description']?.toString(),
      categories: (() {
        final list = _sdkworkAsList(json['categories']);
        if (list == null) {
          throw FormatException('SkillPackageRecord.categories is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          throw FormatException('SkillPackageRecord.tags is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowedRoleCodes']);
        if (list == null) {
          throw FormatException('SkillPackageRecord.allowedRoleCodes is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      coverRef: (() {
        final value = json['coverRef']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.coverRef is required');
        }
        return value;
      })(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshotRefs']);
        if (list == null) {
          throw FormatException('SkillPackageRecord.screenshotRefs is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      status: (() {
        final value = json['status']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.status is required');
        }
        return value;
      })(),
      visibility: (() {
        final value = json['visibility']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.visibility is required');
        }
        return value;
      })(),
      featured: (() {
        final value = json['featured'];
        if (value is! bool) {
          throw FormatException('SkillPackageRecord.featured is required');
        }
        return value;
      })(),
      sortWeight: (() {
        final value = json['sortWeight'];
        if (value is! int) {
          throw FormatException('SkillPackageRecord.sortWeight is required');
        }
        return value;
      })(),
      version: (() {
        final value = json['version']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.version is required');
        }
        return value;
      })(),
      createdAt: (() {
        final value = json['createdAt']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.createdAt is required');
        }
        return value;
      })(),
      updatedAt: (() {
        final value = json['updatedAt']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageRecord.updatedAt is required');
        }
        return value;
      })(),
      deletedAt: json['deletedAt']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'tenantId': tenantId,
      'organizationId': organizationId,
      'ownerUserId': ownerUserId,
      'skillKey': skillKey,
      'packageKey': packageKey,
      'code': code,
      'displayName': displayName,
      'summary': summary,
      'description': description,
      'categories': categories.map((item) => item).toList(),
      'tags': tags.map((item) => item).toList(),
      'allowedRoleCodes': allowedRoleCodes.map((item) => item).toList(),
      'coverRef': coverRef,
      'screenshotRefs': screenshotRefs.map((item) => item).toList(),
      'status': status,
      'visibility': visibility,
      'featured': featured,
      'sortWeight': sortWeight,
      'version': version,
      'createdAt': createdAt,
      'updatedAt': updatedAt,
      'deletedAt': deletedAt,
    };
  }
}

class SkillArtifactRecord {
  final String id;
  final String uuid;
  final String tenantId;
  final String packageId;
  final String versionLabel;
  final SkillArtifactSource source;
  final String invocationKind;
  final String entrypoint;
  final Map<String, dynamic> inputSchema;
  final Map<String, dynamic> outputSchema;
  final Map<String, dynamic> configSchema;
  final Map<String, dynamic> defaultConfig;
  final String? securityProfileId;
  final String status;
  final List<String> capabilityKeys;
  final String? publishedAt;
  final String? yankedAt;
  final String createdAt;

  SkillArtifactRecord({
    required this.id,
    required this.uuid,
    required this.tenantId,
    required this.packageId,
    required this.versionLabel,
    required this.source,
    required this.invocationKind,
    required this.entrypoint,
    required this.inputSchema,
    required this.outputSchema,
    required this.configSchema,
    required this.defaultConfig,
    this.securityProfileId,
    required this.status,
    required this.capabilityKeys,
    this.publishedAt,
    this.yankedAt,
    required this.createdAt
  });

  factory SkillArtifactRecord.fromJson(Map<String, dynamic> json) {
    return SkillArtifactRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.uuid is required');
        }
        return value;
      })(),
      tenantId: (() {
        final value = json['tenantId']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.tenantId is required');
        }
        return value;
      })(),
      packageId: (() {
        final value = json['packageId']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.packageId is required');
        }
        return value;
      })(),
      versionLabel: (() {
        final value = json['versionLabel']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.versionLabel is required');
        }
        return value;
      })(),
      source: (() {
        final map = _sdkworkAsMap(json['source']);
        if (map == null) {
          throw FormatException('SkillArtifactRecord.source is required');
        }
        return SkillArtifactSource.fromJson(map);
      })(),
      invocationKind: (() {
        final value = json['invocationKind']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.invocationKind is required');
        }
        return value;
      })(),
      entrypoint: (() {
        final value = json['entrypoint']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.entrypoint is required');
        }
        return value;
      })(),
      inputSchema: (() {
        final map = _sdkworkAsMap(json['inputSchema']);
        if (map == null) {
          throw FormatException('SkillArtifactRecord.inputSchema is required');
        }
        return map;
      })(),
      outputSchema: (() {
        final map = _sdkworkAsMap(json['outputSchema']);
        if (map == null) {
          throw FormatException('SkillArtifactRecord.outputSchema is required');
        }
        return map;
      })(),
      configSchema: (() {
        final map = _sdkworkAsMap(json['configSchema']);
        if (map == null) {
          throw FormatException('SkillArtifactRecord.configSchema is required');
        }
        return map;
      })(),
      defaultConfig: (() {
        final map = _sdkworkAsMap(json['defaultConfig']);
        if (map == null) {
          throw FormatException('SkillArtifactRecord.defaultConfig is required');
        }
        return map;
      })(),
      securityProfileId: json['securityProfileId']?.toString(),
      status: (() {
        final value = json['status']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.status is required');
        }
        return value;
      })(),
      capabilityKeys: (() {
        final list = _sdkworkAsList(json['capabilityKeys']);
        if (list == null) {
          throw FormatException('SkillArtifactRecord.capabilityKeys is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      publishedAt: json['publishedAt']?.toString(),
      yankedAt: json['yankedAt']?.toString(),
      createdAt: (() {
        final value = json['createdAt']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactRecord.createdAt is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'tenantId': tenantId,
      'packageId': packageId,
      'versionLabel': versionLabel,
      'source': source.toJson(),
      'invocationKind': invocationKind,
      'entrypoint': entrypoint,
      'inputSchema': inputSchema,
      'outputSchema': outputSchema,
      'configSchema': configSchema,
      'defaultConfig': defaultConfig,
      'securityProfileId': securityProfileId,
      'status': status,
      'capabilityKeys': capabilityKeys.map((item) => item).toList(),
      'publishedAt': publishedAt,
      'yankedAt': yankedAt,
      'createdAt': createdAt,
    };
  }
}

class UploadSkillPackageCommand {
  final String fileName;
  final String archive;
  final String? displayName;
  final String? summary;
  final List<String>? categories;
  final List<String>? tags;
  final String? visibility;

  UploadSkillPackageCommand({
    required this.fileName,
    required this.archive,
    this.displayName,
    this.summary,
    this.categories,
    this.tags,
    this.visibility
  });

  factory UploadSkillPackageCommand.fromJson(Map<String, dynamic> json) {
    return UploadSkillPackageCommand(
      fileName: (() {
        final value = json['fileName']?.toString();
        if (value == null) {
          throw FormatException('UploadSkillPackageCommand.fileName is required');
        }
        return value;
      })(),
      archive: (() {
        final value = json['archive']?.toString();
        if (value == null) {
          throw FormatException('UploadSkillPackageCommand.archive is required');
        }
        return value;
      })(),
      displayName: json['displayName']?.toString(),
      summary: json['summary']?.toString(),
      categories: (() {
        final list = _sdkworkAsList(json['categories']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      visibility: json['visibility']?.toString()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'fileName': fileName,
      'archive': archive,
      'displayName': displayName,
      'summary': summary,
      'categories': categories?.map((item) => item).toList(),
      'tags': tags?.map((item) => item).toList(),
      'visibility': visibility,
    };
  }
}

class SkillPackageUploadData {
  final SkillPackageRecord package;
  final SkillArtifactRecord artifact;

  SkillPackageUploadData({
    required this.package,
    required this.artifact
  });

  factory SkillPackageUploadData.fromJson(Map<String, dynamic> json) {
    return SkillPackageUploadData(
      package: (() {
        final map = _sdkworkAsMap(json['package']);
        if (map == null) {
          throw FormatException('SkillPackageUploadData.package is required');
        }
        return SkillPackageRecord.fromJson(map);
      })(),
      artifact: (() {
        final map = _sdkworkAsMap(json['artifact']);
        if (map == null) {
          throw FormatException('SkillPackageUploadData.artifact is required');
        }
        return SkillArtifactRecord.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'package': package.toJson(),
      'artifact': artifact.toJson(),
    };
  }
}

class SkillPackageUploadResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillPackageUploadResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillPackageUploadResponse.fromJson(Map<String, dynamic> json) {
    return SkillPackageUploadResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillPackageUploadResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageUploadResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillCategoryRecord {
  final String id;
  final String uuid;
  final String tenantId;
  final String organizationId;
  final String categoryType;
  final String code;
  final String name;
  final String? description;
  final String? parentId;
  final int sortWeight;
  final String? iconRef;
  final List<String> tags;
  final Map<String, String> attributes;
  final String permissionCode;
  final bool visible;
  final int status;
  final String version;
  final String createdAt;
  final String updatedAt;

  SkillCategoryRecord({
    required this.id,
    required this.uuid,
    required this.tenantId,
    required this.organizationId,
    required this.categoryType,
    required this.code,
    required this.name,
    this.description,
    this.parentId,
    required this.sortWeight,
    required this.iconRef,
    required this.tags,
    required this.attributes,
    required this.permissionCode,
    required this.visible,
    required this.status,
    required this.version,
    required this.createdAt,
    required this.updatedAt
  });

  factory SkillCategoryRecord.fromJson(Map<String, dynamic> json) {
    return SkillCategoryRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.uuid is required');
        }
        return value;
      })(),
      tenantId: (() {
        final value = json['tenantId']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.tenantId is required');
        }
        return value;
      })(),
      organizationId: (() {
        final value = json['organizationId']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.organizationId is required');
        }
        return value;
      })(),
      categoryType: (() {
        final value = json['categoryType']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.categoryType is required');
        }
        return value;
      })(),
      code: (() {
        final value = json['code']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.code is required');
        }
        return value;
      })(),
      name: (() {
        final value = json['name']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.name is required');
        }
        return value;
      })(),
      description: json['description']?.toString(),
      parentId: json['parentId']?.toString(),
      sortWeight: (() {
        final value = json['sortWeight'];
        if (value is! int) {
          throw FormatException('SkillCategoryRecord.sortWeight is required');
        }
        return value;
      })(),
      iconRef: (() {
        if (!json.containsKey('iconRef')) {
          throw FormatException('SkillCategoryRecord.iconRef is required');
        }
        final _sdkworkRequiredValue = json['iconRef'];
        if (_sdkworkRequiredValue == null) {
          return null;
        }
        return (() {
        final value = _sdkworkRequiredValue?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.iconRef is required');
        }
        return value;
      })();
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          throw FormatException('SkillCategoryRecord.tags is required');
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      attributes: (() {
        final map = _sdkworkAsMap(json['attributes']);
        if (map == null) {
          throw FormatException('SkillCategoryRecord.attributes is required');
        }
        final result = <String, String>{};
        map.forEach((key, item) {
          final deserialized = item?.toString();
          if (deserialized is String) {
            result[key] = deserialized;
          }
        });
        return result;
      })(),
      permissionCode: (() {
        final value = json['permissionCode']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.permissionCode is required');
        }
        return value;
      })(),
      visible: (() {
        final value = json['visible'];
        if (value is! bool) {
          throw FormatException('SkillCategoryRecord.visible is required');
        }
        return value;
      })(),
      status: (() {
        final value = json['status'];
        if (value is! int) {
          throw FormatException('SkillCategoryRecord.status is required');
        }
        return value;
      })(),
      version: (() {
        final value = json['version']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.version is required');
        }
        return value;
      })(),
      createdAt: (() {
        final value = json['createdAt']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.createdAt is required');
        }
        return value;
      })(),
      updatedAt: (() {
        final value = json['updatedAt']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoryRecord.updatedAt is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'tenantId': tenantId,
      'organizationId': organizationId,
      'categoryType': categoryType,
      'code': code,
      'name': name,
      'description': description,
      'parentId': parentId,
      'sortWeight': sortWeight,
      'iconRef': iconRef,
      'tags': tags.map((item) => item).toList(),
      'attributes': attributes.map((key, item) => MapEntry(key, item)),
      'permissionCode': permissionCode,
      'visible': visible,
      'status': status,
      'version': version,
      'createdAt': createdAt,
      'updatedAt': updatedAt,
    };
  }
}

class SkillInstallationRecord {
  final String id;
  final String uuid;
  final String tenantId;
  final String organizationId;
  final String subjectKind;
  final String subjectId;
  final String skillId;
  final String packageId;
  final String artifactId;
  final String installedByUserId;
  final String installStatus;
  final bool enabled;
  final Map<String, dynamic> config;
  final String version;
  final String installedAt;
  final String updatedAt;

  SkillInstallationRecord({
    required this.id,
    required this.uuid,
    required this.tenantId,
    required this.organizationId,
    required this.subjectKind,
    required this.subjectId,
    required this.skillId,
    required this.packageId,
    required this.artifactId,
    required this.installedByUserId,
    required this.installStatus,
    required this.enabled,
    required this.config,
    required this.version,
    required this.installedAt,
    required this.updatedAt
  });

  factory SkillInstallationRecord.fromJson(Map<String, dynamic> json) {
    return SkillInstallationRecord(
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.id is required');
        }
        return value;
      })(),
      uuid: (() {
        final value = json['uuid']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.uuid is required');
        }
        return value;
      })(),
      tenantId: (() {
        final value = json['tenantId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.tenantId is required');
        }
        return value;
      })(),
      organizationId: (() {
        final value = json['organizationId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.organizationId is required');
        }
        return value;
      })(),
      subjectKind: (() {
        final value = json['subjectKind']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.subjectKind is required');
        }
        return value;
      })(),
      subjectId: (() {
        final value = json['subjectId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.subjectId is required');
        }
        return value;
      })(),
      skillId: (() {
        final value = json['skillId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.skillId is required');
        }
        return value;
      })(),
      packageId: (() {
        final value = json['packageId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.packageId is required');
        }
        return value;
      })(),
      artifactId: (() {
        final value = json['artifactId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.artifactId is required');
        }
        return value;
      })(),
      installedByUserId: (() {
        final value = json['installedByUserId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.installedByUserId is required');
        }
        return value;
      })(),
      installStatus: (() {
        final value = json['installStatus']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.installStatus is required');
        }
        return value;
      })(),
      enabled: (() {
        final value = json['enabled'];
        if (value is! bool) {
          throw FormatException('SkillInstallationRecord.enabled is required');
        }
        return value;
      })(),
      config: (() {
        final map = _sdkworkAsMap(json['config']);
        if (map == null) {
          throw FormatException('SkillInstallationRecord.config is required');
        }
        return map;
      })(),
      version: (() {
        final value = json['version']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.version is required');
        }
        return value;
      })(),
      installedAt: (() {
        final value = json['installedAt']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.installedAt is required');
        }
        return value;
      })(),
      updatedAt: (() {
        final value = json['updatedAt']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationRecord.updatedAt is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'id': id,
      'uuid': uuid,
      'tenantId': tenantId,
      'organizationId': organizationId,
      'subjectKind': subjectKind,
      'subjectId': subjectId,
      'skillId': skillId,
      'packageId': packageId,
      'artifactId': artifactId,
      'installedByUserId': installedByUserId,
      'installStatus': installStatus,
      'enabled': enabled,
      'config': config,
      'version': version,
      'installedAt': installedAt,
      'updatedAt': updatedAt,
    };
  }
}

class SkillInstallationTargetCommand {
  final String kind;
  final String id;

  SkillInstallationTargetCommand({
    required this.kind,
    required this.id
  });

  factory SkillInstallationTargetCommand.fromJson(Map<String, dynamic> json) {
    return SkillInstallationTargetCommand(
      kind: (() {
        final value = json['kind']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationTargetCommand.kind is required');
        }
        return value;
      })(),
      id: (() {
        final value = json['id']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationTargetCommand.id is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'kind': kind,
      'id': id,
    };
  }
}

class CreateSkillInstallationCommand {
  final String artifactId;
  final SkillInstallationTargetCommand? target;
  final Map<String, dynamic>? config;

  CreateSkillInstallationCommand({
    required this.artifactId,
    this.target,
    this.config
  });

  factory CreateSkillInstallationCommand.fromJson(Map<String, dynamic> json) {
    return CreateSkillInstallationCommand(
      artifactId: (() {
        final value = json['artifactId']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillInstallationCommand.artifactId is required');
        }
        return value;
      })(),
      target: (() {
        final map = _sdkworkAsMap(json['target']);
        return map == null ? null : SkillInstallationTargetCommand.fromJson(map);
      })(),
      config: _sdkworkAsMap(json['config'])
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'artifactId': artifactId,
      'target': target?.toJson(),
      'config': config,
    };
  }
}

class UpdateSkillInstallationCommand {
  final String expectedVersion;
  final String installStatus;
  final String? artifactId;
  final Map<String, dynamic>? config;
  final SkillInstallationTargetCommand? target;

  UpdateSkillInstallationCommand({
    required this.expectedVersion,
    required this.installStatus,
    this.artifactId,
    this.config,
    this.target
  });

  factory UpdateSkillInstallationCommand.fromJson(Map<String, dynamic> json) {
    return UpdateSkillInstallationCommand(
      expectedVersion: (() {
        final value = json['expectedVersion']?.toString();
        if (value == null) {
          throw FormatException('UpdateSkillInstallationCommand.expectedVersion is required');
        }
        return value;
      })(),
      installStatus: (() {
        final value = json['installStatus']?.toString();
        if (value == null) {
          throw FormatException('UpdateSkillInstallationCommand.installStatus is required');
        }
        return value;
      })(),
      artifactId: json['artifactId']?.toString(),
      config: _sdkworkAsMap(json['config']),
      target: (() {
        final map = _sdkworkAsMap(json['target']);
        return map == null ? null : SkillInstallationTargetCommand.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'expectedVersion': expectedVersion,
      'installStatus': installStatus,
      'artifactId': artifactId,
      'config': config,
      'target': target?.toJson(),
    };
  }
}

class CreateSkillArtifactCommand {
  final String versionLabel;
  final SkillArtifactSource source;
  final String invocationKind;
  final String entrypoint;
  final Map<String, dynamic>? inputSchema;
  final Map<String, dynamic>? outputSchema;
  final Map<String, dynamic>? configSchema;
  final Map<String, dynamic>? defaultConfig;
  final String? securityProfileId;
  final String? status;
  final List<String>? capabilityKeys;

  CreateSkillArtifactCommand({
    required this.versionLabel,
    required this.source,
    required this.invocationKind,
    required this.entrypoint,
    this.inputSchema,
    this.outputSchema,
    this.configSchema,
    this.defaultConfig,
    this.securityProfileId,
    this.status,
    this.capabilityKeys
  });

  factory CreateSkillArtifactCommand.fromJson(Map<String, dynamic> json) {
    return CreateSkillArtifactCommand(
      versionLabel: (() {
        final value = json['versionLabel']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillArtifactCommand.versionLabel is required');
        }
        return value;
      })(),
      source: (() {
        final map = _sdkworkAsMap(json['source']);
        if (map == null) {
          throw FormatException('CreateSkillArtifactCommand.source is required');
        }
        return SkillArtifactSource.fromJson(map);
      })(),
      invocationKind: (() {
        final value = json['invocationKind']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillArtifactCommand.invocationKind is required');
        }
        return value;
      })(),
      entrypoint: (() {
        final value = json['entrypoint']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillArtifactCommand.entrypoint is required');
        }
        return value;
      })(),
      inputSchema: _sdkworkAsMap(json['inputSchema']),
      outputSchema: _sdkworkAsMap(json['outputSchema']),
      configSchema: _sdkworkAsMap(json['configSchema']),
      defaultConfig: _sdkworkAsMap(json['defaultConfig']),
      securityProfileId: json['securityProfileId']?.toString(),
      status: json['status']?.toString(),
      capabilityKeys: (() {
        final list = _sdkworkAsList(json['capabilityKeys']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'versionLabel': versionLabel,
      'source': source.toJson(),
      'invocationKind': invocationKind,
      'entrypoint': entrypoint,
      'inputSchema': inputSchema,
      'outputSchema': outputSchema,
      'configSchema': configSchema,
      'defaultConfig': defaultConfig,
      'securityProfileId': securityProfileId,
      'status': status,
      'capabilityKeys': capabilityKeys?.map((item) => item).toList(),
    };
  }
}

class CreateSkillPackageCommand {
  final String skillKey;
  final String? packageKey;
  final String code;
  final String displayName;
  final String? summary;
  final String? description;
  final List<String>? categories;
  final List<String>? tags;
  final List<String>? allowedRoleCodes;
  final String? coverRef;
  final List<String>? screenshotRefs;
  final String? status;
  final String? visibility;
  final bool? featured;
  final int? sortWeight;
  final CreateSkillArtifactCommand initialArtifact;

  CreateSkillPackageCommand({
    required this.skillKey,
    this.packageKey,
    required this.code,
    required this.displayName,
    this.summary,
    this.description,
    this.categories,
    this.tags,
    this.allowedRoleCodes,
    this.coverRef,
    this.screenshotRefs,
    this.status,
    this.visibility,
    this.featured,
    this.sortWeight,
    required this.initialArtifact
  });

  factory CreateSkillPackageCommand.fromJson(Map<String, dynamic> json) {
    return CreateSkillPackageCommand(
      skillKey: (() {
        final value = json['skillKey']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillPackageCommand.skillKey is required');
        }
        return value;
      })(),
      packageKey: json['packageKey']?.toString(),
      code: (() {
        final value = json['code']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillPackageCommand.code is required');
        }
        return value;
      })(),
      displayName: (() {
        final value = json['displayName']?.toString();
        if (value == null) {
          throw FormatException('CreateSkillPackageCommand.displayName is required');
        }
        return value;
      })(),
      summary: json['summary']?.toString(),
      description: json['description']?.toString(),
      categories: (() {
        final list = _sdkworkAsList(json['categories']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      allowedRoleCodes: (() {
        final list = _sdkworkAsList(json['allowedRoleCodes']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      coverRef: json['coverRef']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshotRefs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      status: json['status']?.toString(),
      visibility: json['visibility']?.toString(),
      featured: json['featured'] is bool ? json['featured'] : null,
      sortWeight: json['sortWeight'] is int ? json['sortWeight'] : null,
      initialArtifact: (() {
        final map = _sdkworkAsMap(json['initialArtifact']);
        if (map == null) {
          throw FormatException('CreateSkillPackageCommand.initialArtifact is required');
        }
        return CreateSkillArtifactCommand.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'skillKey': skillKey,
      'packageKey': packageKey,
      'code': code,
      'displayName': displayName,
      'summary': summary,
      'description': description,
      'categories': categories?.map((item) => item).toList(),
      'tags': tags?.map((item) => item).toList(),
      'allowedRoleCodes': allowedRoleCodes?.map((item) => item).toList(),
      'coverRef': coverRef,
      'screenshotRefs': screenshotRefs?.map((item) => item).toList(),
      'status': status,
      'visibility': visibility,
      'featured': featured,
      'sortWeight': sortWeight,
      'initialArtifact': initialArtifact.toJson(),
    };
  }
}

class UpdateOwnSkillPackageCommand {
  final String version;
  final String? displayName;
  final String? summary;
  final String? description;
  final List<String>? categories;
  final List<String>? tags;
  final String? coverRef;
  final List<String>? screenshotRefs;

  UpdateOwnSkillPackageCommand({
    required this.version,
    this.displayName,
    this.summary,
    this.description,
    this.categories,
    this.tags,
    this.coverRef,
    this.screenshotRefs
  });

  factory UpdateOwnSkillPackageCommand.fromJson(Map<String, dynamic> json) {
    return UpdateOwnSkillPackageCommand(
      version: (() {
        final value = json['version']?.toString();
        if (value == null) {
          throw FormatException('UpdateOwnSkillPackageCommand.version is required');
        }
        return value;
      })(),
      displayName: json['displayName']?.toString(),
      summary: json['summary']?.toString(),
      description: json['description']?.toString(),
      categories: (() {
        final list = _sdkworkAsList(json['categories']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      tags: (() {
        final list = _sdkworkAsList(json['tags']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })(),
      coverRef: json['coverRef']?.toString(),
      screenshotRefs: (() {
        final list = _sdkworkAsList(json['screenshotRefs']);
        if (list == null) {
          return null;
        }
        return list
            .map((item) => item?.toString())
            .whereType<String>()
            .toList();
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'version': version,
      'displayName': displayName,
      'summary': summary,
      'description': description,
      'categories': categories?.map((item) => item).toList(),
      'tags': tags?.map((item) => item).toList(),
      'coverRef': coverRef,
      'screenshotRefs': screenshotRefs?.map((item) => item).toList(),
    };
  }
}

class SkillsPageData {
  final List<SkillRecord> items;
  final PageInfo pageInfo;

  SkillsPageData({
    required this.items,
    required this.pageInfo
  });

  factory SkillsPageData.fromJson(Map<String, dynamic> json) {
    return SkillsPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SkillsPageData.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : SkillRecord.fromJson(map);
      })())
            .whereType<SkillRecord>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SkillsPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item.toJson()).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SkillsListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillsListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillsListResponse.fromJson(Map<String, dynamic> json) {
    return SkillsListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillsListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillsListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillResourceData {
  final SkillRecord item;

  SkillResourceData({
    required this.item
  });

  factory SkillResourceData.fromJson(Map<String, dynamic> json) {
    return SkillResourceData(
      item: (() {
        final map = _sdkworkAsMap(json['item']);
        if (map == null) {
          throw FormatException('SkillResourceData.item is required');
        }
        return SkillRecord.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'item': item.toJson(),
    };
  }
}

class SkillResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillResponse.fromJson(Map<String, dynamic> json) {
    return SkillResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillPackagesPageData {
  final List<SkillPackageRecord> items;
  final PageInfo pageInfo;

  SkillPackagesPageData({
    required this.items,
    required this.pageInfo
  });

  factory SkillPackagesPageData.fromJson(Map<String, dynamic> json) {
    return SkillPackagesPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SkillPackagesPageData.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : SkillPackageRecord.fromJson(map);
      })())
            .whereType<SkillPackageRecord>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SkillPackagesPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item.toJson()).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SkillPackagesListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillPackagesListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillPackagesListResponse.fromJson(Map<String, dynamic> json) {
    return SkillPackagesListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillPackagesListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillPackagesListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillPackageResourceData {
  final SkillPackageRecord item;

  SkillPackageResourceData({
    required this.item
  });

  factory SkillPackageResourceData.fromJson(Map<String, dynamic> json) {
    return SkillPackageResourceData(
      item: (() {
        final map = _sdkworkAsMap(json['item']);
        if (map == null) {
          throw FormatException('SkillPackageResourceData.item is required');
        }
        return SkillPackageRecord.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'item': item.toJson(),
    };
  }
}

class SkillPackageResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillPackageResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillPackageResponse.fromJson(Map<String, dynamic> json) {
    return SkillPackageResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillPackageResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillPackageResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillArtifactsPageData {
  final List<SkillArtifactRecord> items;
  final PageInfo pageInfo;

  SkillArtifactsPageData({
    required this.items,
    required this.pageInfo
  });

  factory SkillArtifactsPageData.fromJson(Map<String, dynamic> json) {
    return SkillArtifactsPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SkillArtifactsPageData.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : SkillArtifactRecord.fromJson(map);
      })())
            .whereType<SkillArtifactRecord>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SkillArtifactsPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item.toJson()).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SkillArtifactsListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillArtifactsListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillArtifactsListResponse.fromJson(Map<String, dynamic> json) {
    return SkillArtifactsListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillArtifactsListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactsListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillArtifactResourceData {
  final SkillArtifactRecord item;

  SkillArtifactResourceData({
    required this.item
  });

  factory SkillArtifactResourceData.fromJson(Map<String, dynamic> json) {
    return SkillArtifactResourceData(
      item: (() {
        final map = _sdkworkAsMap(json['item']);
        if (map == null) {
          throw FormatException('SkillArtifactResourceData.item is required');
        }
        return SkillArtifactRecord.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'item': item.toJson(),
    };
  }
}

class SkillArtifactResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillArtifactResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillArtifactResponse.fromJson(Map<String, dynamic> json) {
    return SkillArtifactResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillArtifactResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillArtifactResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillCategoriesPageData {
  final List<SkillCategoryRecord> items;
  final PageInfo pageInfo;

  SkillCategoriesPageData({
    required this.items,
    required this.pageInfo
  });

  factory SkillCategoriesPageData.fromJson(Map<String, dynamic> json) {
    return SkillCategoriesPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SkillCategoriesPageData.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : SkillCategoryRecord.fromJson(map);
      })())
            .whereType<SkillCategoryRecord>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SkillCategoriesPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item.toJson()).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SkillCategoriesListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillCategoriesListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillCategoriesListResponse.fromJson(Map<String, dynamic> json) {
    return SkillCategoriesListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillCategoriesListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillCategoriesListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillInstallationsPageData {
  final List<SkillInstallationRecord> items;
  final PageInfo pageInfo;

  SkillInstallationsPageData({
    required this.items,
    required this.pageInfo
  });

  factory SkillInstallationsPageData.fromJson(Map<String, dynamic> json) {
    return SkillInstallationsPageData(
      items: (() {
        final list = _sdkworkAsList(json['items']);
        if (list == null) {
          throw FormatException('SkillInstallationsPageData.items is required');
        }
        return list
            .map((item) => (() {
        final map = _sdkworkAsMap(item);
        return map == null ? null : SkillInstallationRecord.fromJson(map);
      })())
            .whereType<SkillInstallationRecord>()
            .toList();
      })(),
      pageInfo: (() {
        final map = _sdkworkAsMap(json['pageInfo']);
        if (map == null) {
          throw FormatException('SkillInstallationsPageData.pageInfo is required');
        }
        return PageInfo.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'items': items.map((item) => item.toJson()).toList(),
      'pageInfo': pageInfo.toJson(),
    };
  }
}

class SkillInstallationsListResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillInstallationsListResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillInstallationsListResponse.fromJson(Map<String, dynamic> json) {
    return SkillInstallationsListResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillInstallationsListResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationsListResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}

class SkillInstallationResourceData {
  final SkillInstallationRecord item;

  SkillInstallationResourceData({
    required this.item
  });

  factory SkillInstallationResourceData.fromJson(Map<String, dynamic> json) {
    return SkillInstallationResourceData(
      item: (() {
        final map = _sdkworkAsMap(json['item']);
        if (map == null) {
          throw FormatException('SkillInstallationResourceData.item is required');
        }
        return SkillInstallationRecord.fromJson(map);
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'item': item.toJson(),
    };
  }
}

class SkillInstallationResponse {
  final int code;
  final dynamic data;
  final String traceId;

  SkillInstallationResponse({
    required this.code,
    required this.data,
    required this.traceId
  });

  factory SkillInstallationResponse.fromJson(Map<String, dynamic> json) {
    return SkillInstallationResponse(
      code: (() {
        final value = json['code'];
        if (value is! int) {
          throw FormatException('SkillInstallationResponse.code is required');
        }
        return value;
      })(),
      data: json['data'],
      traceId: (() {
        final value = json['traceId']?.toString();
        if (value == null) {
          throw FormatException('SkillInstallationResponse.traceId is required');
        }
        return value;
      })()
    );
  }

  Map<String, dynamic> toJson() {
    return <String, dynamic>{
      'code': code,
      'data': data,
      'traceId': traceId,
    };
  }
}
